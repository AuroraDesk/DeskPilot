using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Interop;
using Microsoft.Extensions.Logging;

namespace DeskPilot.Shell.Hotkeys;

/// <summary>
/// Registers global hotkeys with <c>RegisterHotKey</c> on a message-only window, so the
/// application owns no visible window for this purpose.
/// </summary>
public sealed class HotkeyService : IDisposable
{
    private const int WmHotkey = 0x0312;
    private const int HotkeyId = 0xD35A;

    private readonly ILogger<HotkeyService>? _logger;
    private readonly HwndSource _source;
    private bool _registered;
    private bool _disposed;

    public HotkeyService(ILogger<HotkeyService>? logger = null)
    {
        _logger = logger;

        var parameters = new HwndSourceParameters("DeskPilot.HotkeyWindow")
        {
            WindowStyle = 0,
            ExtendedWindowStyle = 0,
            Width = 0,
            Height = 0,
            // HWND_MESSAGE: a message-only window that never appears on screen.
            ParentWindow = new IntPtr(-3)
        };

        _source = new HwndSource(parameters);
        _source.AddHook(WndProc);
    }

    /// <summary>Raised when the registered hotkey is pressed.</summary>
    public event EventHandler? Pressed;

    /// <summary>The gesture that is currently registered, if any.</summary>
    public HotkeyGesture? ActiveGesture { get; private set; }

    /// <summary>
    /// Registers <paramref name="gesture"/>. Returns false when the hotkey is already taken.
    /// </summary>
    public bool TryRegister(HotkeyGesture gesture)
    {
        ObjectDisposedException.ThrowIf(_disposed, this);

        Unregister();

        var ok = RegisterHotKey(_source.Handle, HotkeyId, gesture.Modifiers, gesture.VirtualKey);
        if (!ok)
        {
            var error = Marshal.GetLastWin32Error();
            _logger?.LogWarning(
                "Hotkey {Gesture} could not be registered (Win32 error {Error}); it is probably taken by another application.",
                gesture.ToDisplayString(),
                error);
            return false;
        }

        _registered = true;
        ActiveGesture = gesture;
        _logger?.LogInformation("Hotkey registered: {Gesture}", gesture.ToDisplayString());
        return true;
    }

    /// <summary>
    /// Registers <see cref="HotkeyGesture.Default"/>; when it is busy, falls back to
    /// <see cref="HotkeyGesture.Fallback"/> and reports which one won.
    /// </summary>
    public bool TryRegisterWithFallback(out HotkeyGesture registered, out bool usedFallback)
        => TryRegisterWithFallback(HotkeyGesture.Default, out registered, out usedFallback);

    /// <summary>
    /// Registers <paramref name="preferred"/>; when it is busy, falls back to
    /// <see cref="HotkeyGesture.Fallback"/> and reports which one won.
    /// </summary>
    public bool TryRegisterWithFallback(
        HotkeyGesture preferred,
        out HotkeyGesture registered,
        out bool usedFallback)
    {
        if (TryRegister(preferred))
        {
            registered = preferred;
            usedFallback = false;
            return true;
        }

        if (preferred != HotkeyGesture.Fallback && TryRegister(HotkeyGesture.Fallback))
        {
            registered = HotkeyGesture.Fallback;
            usedFallback = true;
            return true;
        }

        registered = preferred;
        usedFallback = false;
        return false;
    }

    public void Unregister()
    {
        if (!_registered || _disposed)
        {
            return;
        }

        UnregisterHotKey(_source.Handle, HotkeyId);
        _registered = false;
        ActiveGesture = null;
    }

    private IntPtr WndProc(IntPtr hwnd, int message, IntPtr wParam, IntPtr lParam, ref bool handled)
    {
        if (message == WmHotkey && wParam.ToInt32() == HotkeyId)
        {
            handled = true;
            Pressed?.Invoke(this, EventArgs.Empty);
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
        Unregister();
        _source.RemoveHook(WndProc);
        _source.Dispose();
    }

    [DllImport("user32.dll", SetLastError = true)]
    private static extern bool RegisterHotKey(IntPtr hWnd, int id, uint fsModifiers, uint vk);

    [DllImport("user32.dll", SetLastError = true)]
    private static extern bool UnregisterHotKey(IntPtr hWnd, int id);
}
