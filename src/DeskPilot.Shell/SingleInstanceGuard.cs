using System.Runtime.InteropServices;
using System.Text;
using System.Windows.Interop;
using DeskPilot.Core.Configuration;

namespace DeskPilot.Shell;

/// <summary>
/// Guarantees a single running instance. The first process acquires a named mutex and hosts
/// a message-only window; later processes see the mutex is already taken, forward a command
/// (<see cref="AppCommand"/> serialised as JSON) to the primary instance over
/// <c>WM_COPYDATA</c>, and exit. No visible window is created for this purpose, so the palette
/// is simply brought back up and the requested action is performed there.
/// </summary>
public sealed class SingleInstanceGuard : IDisposable
{
    /// <summary>
    /// Unique, machine-wide name for the owned mutex. Must be stable across processes; the
    /// value itself only has to be unique to this application.
    /// </summary>
    public const string MutexName = "DeskPilot_SingleInstance_9F4C73";

    private const int HwndBroadcast = 0xFFFF;
    private const int WmCopydata = 0x004A;

    private static readonly System.Text.Json.JsonSerializerOptions JsonOptions = new()
    {
        PropertyNamingPolicy = System.Text.Json.JsonNamingPolicy.CamelCase
    };

    private readonly Mutex _mutex;
    private readonly HwndSource? _source;
    private readonly int _activateMessage;
    private bool _isOwner;
    private bool _disposed;

    public SingleInstanceGuard()
    {
        _mutex = new Mutex(initiallyOwned: true, MutexName, out var createdNew);
        _isOwner = createdNew;

        if (!_isOwner)
        {
            // Register a message id valid in this process, broadcast it to the primary
            // instance's message-only window so it can send the command back to the sender.
            _activateMessage = RegisterWindowMessage("DeskPilot.ActivatePalette");
            _source = null;
        }
        else
        {
            var parameters = new HwndSourceParameters("DeskPilot.SingleInstanceWindow")
            {
                WindowStyle = 0,
                ExtendedWindowStyle = 0,
                Width = 0,
                Height = 0,
                ParentWindow = new IntPtr(-3) // HWND_MESSAGE.
            };
            _source = new HwndSource(parameters);
            _source.AddHook(WndProc);
            _activateMessage = RegisterWindowMessage("DeskPilot.ActivatePalette");
        }
    }

    /// <summary>True when this process is the primary (owning) instance.</summary>
    public bool IsPrimaryInstance => _isOwner;

    /// <summary>
    /// Raised on the primary instance when another start forwards a command, e.g. a
    /// <c>deskpilot://</c> URL or a "copy path" request.
    /// </summary>
    public event EventHandler<AppCommand>? CommandReceived;

    /// <summary>Raised on the primary instance when another start opens the palette.</summary>
    public event EventHandler? ActivateRequested;

    /// <summary>
    /// Forwards a command to the primary instance. Returns true when the message was sent.
    /// </summary>
    public bool ForwardCommand(AppCommand command)
    {
        if (_isOwner || command is null)
        {
            return false;
        }

        var json = System.Text.Json.JsonSerializer.Serialize(command, JsonOptions);
        var data = Encoding.Unicode.GetBytes(json);

        var copyData = new COPYDATASTRUCT
        {
            DwData = new IntPtr(_activateMessage),
            CbData = data.Length,
            LpData = Marshal.AllocHGlobal(data.Length)
        };

        try
        {
            Marshal.Copy(data, 0, copyData.LpData, data.Length);
            SendMessage(new IntPtr(HwndBroadcast), WmCopydata, IntPtr.Zero, ref copyData);
            return true;
        }
        finally
        {
            if (copyData.LpData != IntPtr.Zero)
            {
                Marshal.FreeHGlobal(copyData.LpData);
            }
        }
    }

    private IntPtr WndProc(IntPtr hwnd, int message, IntPtr wParam, IntPtr lParam, ref bool handled)
    {
        if (message == _activateMessage)
        {
            handled = true;
            ActivateRequested?.Invoke(this, EventArgs.Empty);
            return IntPtr.Zero;
        }

        if (message == WmCopydata)
        {
            var command = ReadCommand(lParam);
            if (command is not null)
            {
                handled = true;
                CommandReceived?.Invoke(this, command);
            }

            return IntPtr.Zero;
        }

        return IntPtr.Zero;
    }

    private static AppCommand? ReadCommand(IntPtr lParam)
    {
        try
        {
            var data = Marshal.PtrToStructure<COPYDATASTRUCT>(lParam);
            if (data.LpData == IntPtr.Zero || data.CbData <= 0)
            {
                return null;
            }

            var bytes = new byte[data.CbData];
            Marshal.Copy(data.LpData, bytes, 0, bytes.Length);
            var json = Encoding.Unicode.GetString(bytes).TrimEnd('\0');
            return System.Text.Json.JsonSerializer.Deserialize<AppCommand>(json, JsonOptions);
        }
        catch (Exception ex) when (ex is ArgumentException or System.Text.Json.JsonException or AccessViolationException)
        {
            return null;
        }
    }

    public void Dispose()
    {
        if (_disposed)
        {
            return;
        }

        _disposed = true;

        if (_source is not null)
        {
            _source.RemoveHook(WndProc);
            _source.Dispose();
        }

        if (_isOwner)
        {
            try
            {
                _mutex.ReleaseMutex();
            }
            catch (ApplicationException)
            {
                // Already released or not owned in this thread context.
            }
        }

        _mutex.Dispose();
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct COPYDATASTRUCT
    {
        public IntPtr DwData;
        public int CbData;
        public IntPtr LpData;
    }

    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    private static extern int RegisterWindowMessage(string lpString);

    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    private static extern IntPtr SendMessage(IntPtr hWnd, int Msg, IntPtr wParam, ref COPYDATASTRUCT lParam);
}