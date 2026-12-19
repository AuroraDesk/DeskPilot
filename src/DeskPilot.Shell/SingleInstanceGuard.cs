using System.Runtime.InteropServices;
using System.Windows.Interop;

namespace DeskPilot.Shell;

/// <summary>
/// Guarantees a single running instance. The first process acquires a named mutex and hosts
/// a message-only window; later processes see the mutex is already taken, broadcast a
/// registered message that asks the primary window to open the palette, and exit. No visible
/// window is created for this purpose, so the palette is simply brought back up.
/// </summary>
public sealed class SingleInstanceGuard : IDisposable
{
    /// <summary>
    /// Unique, machine-wide name for the owned mutex. Must be stable across processes; the
    /// value itself only has to be unique to this application.
    /// </summary>
    public const string MutexName = "DeskPilot_SingleInstance_9F4C73";

    private const int HwndBroadcast = 0xFFFF;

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
            // Register a message id valid in this process, broadcast it, then let this
            // process exit. The primary instance listens for the same id.
            _activateMessage = RegisterWindowMessage("DeskPilot.ActivatePalette");
            _source = null;
            SendMessage(new IntPtr(HwndBroadcast), _activateMessage, IntPtr.Zero, IntPtr.Zero);
            return;
        }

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

    /// <summary>True when this process is the primary (owning) instance.</summary>
    public bool IsPrimaryInstance => _isOwner;

    /// <summary>Raised on the primary instance when another start asks it to open the palette.</summary>
    public event EventHandler? ActivateRequested;

    private IntPtr WndProc(IntPtr hwnd, int message, IntPtr wParam, IntPtr lParam, ref bool handled)
    {
        if (message == _activateMessage)
        {
            handled = true;
            ActivateRequested?.Invoke(this, EventArgs.Empty);
        }

        return IntPtr.Zero;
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

    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    private static extern int RegisterWindowMessage(string lpString);

    [DllImport("user32.dll")]
    private static extern IntPtr SendMessage(IntPtr hWnd, int Msg, IntPtr wParam, IntPtr lParam);
}