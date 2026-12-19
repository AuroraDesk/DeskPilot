using System.IO;
using System.Text;
using Microsoft.Extensions.Logging;

namespace DeskPilot.App.Logging;

/// <summary>
/// Writes log entries to a single <c>app.log</c> file. Paths are safe to log;
/// file contents never are.
/// </summary>
public sealed class FileLoggerProvider : ILoggerProvider
{
    private readonly object _gate = new();
    private readonly string _filePath;

    public FileLoggerProvider(string filePath)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(filePath);
        _filePath = filePath;
    }

    public ILogger CreateLogger(string categoryName) => new FileLogger(_filePath, _gate, categoryName);

    public void Dispose()
    {
    }

    private sealed class FileLogger : ILogger
    {
        private readonly object _gate;
        private readonly string _filePath;
        private readonly string _categoryName;

        public FileLogger(string filePath, object gate, string categoryName)
        {
            _filePath = filePath;
            _gate = gate;
            _categoryName = categoryName;
        }

        public IDisposable? BeginScope<TState>(TState state)
            where TState : notnull => null;

        public bool IsEnabled(LogLevel logLevel) => logLevel != LogLevel.None;

        public void Log<TState>(
            LogLevel logLevel,
            EventId eventId,
            TState state,
            Exception? exception,
            Func<TState, Exception?, string> formatter)
        {
            if (!IsEnabled(logLevel))
            {
                return;
            }

            var builder = new StringBuilder();
            builder.Append(DateTimeOffset.Now.ToString(
                "yyyy-MM-dd HH:mm:ss.fff zzz",
                System.Globalization.CultureInfo.InvariantCulture));
            builder.Append(" [").Append(Abbreviate(logLevel)).Append("] ");
            builder.Append(_categoryName);
            builder.Append(" | ").Append(formatter(state, exception));

            if (exception is not null)
            {
                builder.Append(" | ").AppendLine(exception.ToString());
            }

            var line = builder.ToString();

            try
            {
                lock (_gate)
                {
                    var directory = Path.GetDirectoryName(_filePath);
                    if (!string.IsNullOrEmpty(directory))
                    {
                        Directory.CreateDirectory(directory);
                    }

                    File.AppendAllText(_filePath, line + Environment.NewLine, Encoding.UTF8);
                }
            }
            catch (IOException)
            {
                // Logging must never take the application down.
            }
            catch (UnauthorizedAccessException)
            {
                // Logging must never take the application down.
            }
        }

        private static string Abbreviate(LogLevel logLevel) => logLevel switch
        {
            LogLevel.Trace => "TRC",
            LogLevel.Debug => "DBG",
            LogLevel.Information => "INF",
            LogLevel.Warning => "WRN",
            LogLevel.Error => "ERR",
            LogLevel.Critical => "CRT",
            _ => "???"
        };
    }
}
