using System.Threading.Channels;
using DeskPilot.Core.Security;
using DeskPilot.Data.Repositories;
using DeskPilot.Rules.Models;

namespace DeskPilot.Rules;

/// <summary>
/// Applies planned operations one at a time on a background worker fed by a
/// <see cref="Channel{RuleJob}"/>. A single consumer keeps file system access serial, so two
/// rules can never race over the same file.
/// </summary>
/// <remarks>
/// The journal row is written <em>before</em> the change. If the change fails, the row is
/// marked undone, so the journal never claims a change that did not happen. Files are only
/// ever moved or renamed, never deleted.
/// <para>
/// This project has no logging dependency; the caller logs from <see cref="JobCompleted"/>.
/// </para>
/// </remarks>
public sealed class RuleExecutor : IDisposable
{
    private const int ChannelCapacity = 256;

    private readonly Channel<RuleJob> _channel = Channel.CreateBounded<RuleJob>(
        new BoundedChannelOptions(ChannelCapacity)
        {
            SingleReader = true,
            SingleWriter = false,
            FullMode = BoundedChannelFullMode.Wait
        });

    private readonly JournalRepository _journal;
    private readonly PathGuard _guard;
    private readonly CancellationTokenSource _cts = new();
    private readonly Task _worker;

    private int _disposed;

    public RuleExecutor(JournalRepository journal, PathGuard guard)
    {
        ArgumentNullException.ThrowIfNull(journal);
        ArgumentNullException.ThrowIfNull(guard);

        _journal = journal;
        _guard = guard;

        _worker = Task.Run(() => RunAsync(_cts.Token));
    }

    /// <summary>Raised after every job finishes, with its report.</summary>
    public event EventHandler<JobReport>? JobCompleted;

    /// <summary>
    /// Roots every operation is re-checked against at execution time. The caller keeps this
    /// in sync with the configured roots.
    /// </summary>
    public IReadOnlyList<string> Roots { get; set; } = [];

    /// <summary>
    /// Queues a job. Returns false when the queue is closed, which the caller reports to the
    /// user instead of dropping the job silently.
    /// </summary>
    public bool Enqueue(RuleJob job)
    {
        ArgumentNullException.ThrowIfNull(job);

        try
        {
            return _channel.Writer.TryWrite(job);
        }
        catch (ChannelClosedException)
        {
            return false;
        }
    }

    /// <summary>Stops accepting jobs and waits for the queue to drain.</summary>
    public async Task DrainAsync(TimeSpan timeout)
    {
        _channel.Writer.TryComplete();

        using var cts = new CancellationTokenSource(timeout);
        try
        {
            await _worker.WaitAsync(cts.Token).ConfigureAwait(false);
        }
        catch (OperationCanceledException)
        {
            // Shutting down with work still queued; nothing else to do.
        }
    }

    private async Task RunAsync(CancellationToken token)
    {
        try
        {
            await foreach (var job in _channel.Reader.ReadAllAsync(token).ConfigureAwait(false))
            {
                JobReport report;

                try
                {
                    report = await ExecuteAsync(job, token).ConfigureAwait(false);
                }
                catch (OperationCanceledException) when (token.IsCancellationRequested)
                {
                    break;
                }
                catch (Exception ex)
                {
                    report = new JobReport
                    {
                        Reports = job.Operations
                            .Select(o => OperationReport.Of(o, OperationResult.Failed, ex.Message))
                            .ToList(),
                        DryRun = job.DryRun
                    };
                }

                JobCompleted?.Invoke(this, report);
            }
        }
        catch (OperationCanceledException)
        {
            // Shutting down.
        }
    }

    private async Task<JobReport> ExecuteAsync(RuleJob job, CancellationToken token)
    {
        var reports = new List<OperationReport>(job.Operations.Count);

        foreach (var operation in job.Operations)
        {
            token.ThrowIfCancellationRequested();

            reports.Add(job.DryRun
                ? Simulate(operation)
                : await ApplyAsync(operation).ConfigureAwait(false));
        }

        return new JobReport { Reports = reports, DryRun = job.DryRun };
    }

    private static OperationReport Simulate(PlannedOperation operation)
    {
        // A dry-run never touches the disk. The planner already rejected everything outside
        // the whitelist, so the preview matches what a real run would do.
        return operation.IsExecutable
            ? OperationReport.Of(operation, OperationResult.Simulated)
            : OperationReport.Of(operation, OperationResult.Skipped, operation.SkipReason);
    }

    private Task<OperationReport> ApplyAsync(PlannedOperation operation)
    {
        if (!operation.IsExecutable)
        {
            return Task.FromResult(OperationReport.Of(operation, OperationResult.Skipped, operation.SkipReason));
        }

        // Re-check both ends against the configured roots: the file system and the root list
        // may have changed since the plan was built.
        var roots = Roots;

        if (!_guard.IsAllowed(operation.SourcePath, roots) ||
            !_guard.IsAllowed(operation.DestinationPath, roots))
        {
            return Task.FromResult(
                OperationReport.Of(operation, OperationResult.Skipped, "вне белого списка"));
        }

        // A move must stay on the same volume. File.Move would silently copy-and-delete
        // across volumes, which violates the "never delete" guarantee, so it is rejected
        // instead of guessed at.
        if (!OnSameVolume(operation.SourcePath, operation.DestinationPath))
        {
            return Task.FromResult(
                OperationReport.Of(operation, OperationResult.Skipped, "перемещение между дисками запрещено"));
        }

        // A junction may point a path that *looks* inside a root to a location outside of it.
        // Resolve the reparse target of the destination folder and re-check it so the move can
        // not escape the whitelist through a link.
        if (!ResolvedDestinationStaysAllowed(operation.DestinationPath, roots))
        {
            return Task.FromResult(
                OperationReport.Of(operation, OperationResult.Skipped, "назначение ведёт за пределы белого списка"));
        }

        if (!File.Exists(operation.SourcePath))
        {
            return Task.FromResult(OperationReport.Of(operation, OperationResult.Skipped, "исходный файл исчез"));
        }

        if (File.Exists(operation.DestinationPath))
        {
            return Task.FromResult(
                OperationReport.Of(operation, OperationResult.Skipped, "файл назначения уже существует"));
        }

        var op = operation.ActionType == RuleActionType.Move ? "move" : "rename";

        // Journal first, change second: a crash between the two leaves a row to undo.
        var journalId = _journal.Append(
            operation.Rule.Id > 0 ? operation.Rule.Id : null,
            op,
            operation.SourcePath,
            operation.DestinationPath,
            DateTimeOffset.UtcNow);

        try
        {
            File.Move(operation.SourcePath, operation.DestinationPath);
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or DirectoryNotFoundException)
        {
            _journal.MarkUndone(journalId);
            return Task.FromResult(OperationReport.Of(operation, OperationResult.Failed, ex.Message));
        }

        return Task.FromResult(OperationReport.Of(operation, OperationResult.Applied));
    }

    private static bool OnSameVolume(string source, string destination)
    {
        try
        {
            return string.Equals(
                Path.GetPathRoot(source),
                Path.GetPathRoot(destination),
                StringComparison.OrdinalIgnoreCase);
        }
        catch (Exception ex) when (ex is ArgumentException or NotSupportedException or PathTooLongException)
        {
            return false;
        }
    }

    /// <summary>
    /// True when the reparse-target of the destination folder (a junction, symbolic link or
    /// mount point) still sits inside an allowed root. A destination that does not exist yet
    /// falls back to its nearest existing ancestor, because the folder being moved into may
    /// not have been created.
    /// </summary>
    private bool ResolvedDestinationStaysAllowed(string destination, IReadOnlyList<string> roots)
    {
        var directory = Path.GetDirectoryName(destination);
        if (string.IsNullOrWhiteSpace(directory))
        {
            return false;
        }

        foreach (var candidate in ExistingAncestors(directory))
        {
            if (Resolve(candidate, _guard, roots) is { } resolved && _guard.IsAllowed(resolved, roots))
            {
                return true;
            }
        }

        return false;
    }

    private static IEnumerable<string> ExistingAncestors(string directory)
    {
        var current = directory;
        while (!string.IsNullOrWhiteSpace(current))
        {
            if (Directory.Exists(current))
            {
                yield return current;
            }

            var parent = Path.GetDirectoryName(current);
            if (string.Equals(parent, current, StringComparison.OrdinalIgnoreCase))
            {
                yield break;
            }

            current = parent ?? string.Empty;
        }
    }

    /// <summary>
    /// Resolves reparse points in <paramref name="path"/>. Returns the first existing path with
    /// no link left in it, or the original path when there is no link. Even a methodically
    /// intermediate chain of links is unwound by repeatedly resolving each remaining link.
    /// </summary>
    private static string? Resolve(string path, PathGuard guard, IReadOnlyList<string> roots)
    {
        var current = path;

        for (var i = 0; i < 16; i++)
        {
            var info = new DirectoryInfo(current);
            FileSystemInfo? target;
            try
            {
                target = info.LinkTarget is not null ? info.ResolveLinkTarget(returnFinalTarget: false) : null;
            }
            catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
            {
                return null;
            }

            if (target is null)
            {
                return current;
            }

            // The link points outside every allowed root: stop and report that.
            if (!guard.IsAllowed(target.FullName, roots))
            {
                return target.FullName;
            }

            current = target.FullName;
        }

        return current;
    }

    public void Dispose()
    {
        if (Interlocked.Exchange(ref _disposed, 1) != 0)
        {
            return;
        }

        _channel.Writer.TryComplete();
        _cts.Cancel();

        try
        {
            _worker.Wait(TimeSpan.FromSeconds(2));
        }
        catch (AggregateException)
        {
            // Best effort on shutdown.
        }

        _cts.Dispose();
    }
}
