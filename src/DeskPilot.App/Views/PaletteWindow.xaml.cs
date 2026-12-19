using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Input;
using System.Windows.Interop;
using System.Windows.Threading;
using DeskPilot.App.Services;
using DeskPilot.App.ViewModels;
using Microsoft.Extensions.Logging;

namespace DeskPilot.App.Views;

/// <summary>
/// The command palette window: a borderless, topmost tool window that never appears in
/// Alt+Tab or the taskbar and hides itself when it loses focus.
/// </summary>
public partial class PaletteWindow : Window
{
    private const int GwlExstyle = -20;
    private const int SwpNozorder = 0x0002;
    private const int SwpNosize = 0x0001;
    private const int SwpNoactivate = 0x0010;
    private const int ExToolwindow = 0x00000080;

    /// <summary>
    /// After the window is shown Windows may still refuse to give it the foreground for a
    /// moment (foreground lock), so deactivation is ignored for this short window.
    /// </summary>
    private static readonly TimeSpan DeactivationGrace = TimeSpan.FromMilliseconds(1500);

    private readonly PaletteViewModel _viewModel;
    private readonly ThemeService _theme;
    private readonly ILogger<PaletteWindow>? _logger;

    private bool _ignoreDeactivation;
    private DateTime _deactivationAllowedAt = DateTime.MinValue;

    public PaletteWindow(
        PaletteViewModel viewModel,
        ThemeService theme,
        ILogger<PaletteWindow>? logger = null)
    {
        InitializeComponent();

        _viewModel = viewModel;
        _theme = theme;
        _logger = logger;
        DataContext = viewModel;

        _theme.Apply(this);
        _theme.Changed += (_, _) => Dispatcher.BeginInvoke(() =>
        {
            _theme.Apply(this);
            _viewModel.RefreshHighlights();
        });

        _viewModel.RequestClose += (_, _) => HidePalette();

        SourceInitialized += (_, _) => ApplyToolWindowStyle();
        PreviewKeyDown += OnPreviewKeyDown;
        Deactivated += (_, _) => OnDeactivated();

        // Every time the palette becomes visible the input starts from a clean state and
        // the caret is already in the search box.
        IsVisibleChanged += (_, _) =>
        {
            if (!IsVisible)
            {
                return;
            }

            _viewModel.ResetCommand.Execute(null);
            Dispatcher.BeginInvoke(() => SearchBox.Focus(), DispatcherPriority.Input);
        };
    }

    /// <summary>
    /// Shows the palette and reliably brings it to the foreground. <see cref="Window.Show"/>
    /// followed by <see cref="Window.Activate"/> is not enough when the request comes from a
    /// global hotkey: Windows blocks the foreground change, the window immediately reports
    /// <see cref="Window.Deactivated"/> and would hide itself again.
    /// </summary>
    public void ShowPalette()
    {
        _deactivationAllowedAt = DateTime.UtcNow + DeactivationGrace;

        if (!IsVisible)
        {
            Show();
        }

        ForceForeground();

        _viewModel.ResetCommand.Execute(null);
        Dispatcher.BeginInvoke(
            () =>
            {
                ForceForeground();
                SearchBox.Focus();
                Keyboard.Focus(SearchBox);
            },
            DispatcherPriority.Input);

        _logger?.LogDebug("Palette shown.");
    }

    /// <summary>Hides the palette without closing the window.</summary>
    public void HidePalette()
    {
        _ignoreDeactivation = true;
        Hide();
        _ignoreDeactivation = false;
        _logger?.LogDebug("Palette hidden.");
    }

    /// <summary>
    /// Attaches to the foreground thread so that <c>SetForegroundWindow</c> is allowed.
    /// </summary>
    private void ForceForeground()
    {
        var handle = new WindowInteropHelper(this).Handle;
        if (handle == IntPtr.Zero)
        {
            return;
        }

        var foreground = GetForegroundWindow();
        var foregroundThread = foreground == IntPtr.Zero
            ? 0
            : GetWindowThreadProcessId(foreground, IntPtr.Zero);
        var ownThread = GetCurrentThreadId();
        var attached = false;

        if (foregroundThread != 0 && foregroundThread != ownThread)
        {
            attached = AttachThreadInput(foregroundThread, ownThread, true);
        }

        try
        {
            SetForegroundWindow(handle);
            SetFocus(handle);
            Activate();
        }
        finally
        {
            if (attached)
            {
                AttachThreadInput(foregroundThread, ownThread, false);
            }
        }
    }

    /// <summary>
    /// Marks the window as a tool window so it stays out of Alt+Tab and the taskbar.
    /// </summary>
    private void ApplyToolWindowStyle()
    {
        var handle = new WindowInteropHelper(this).Handle;
        if (handle == IntPtr.Zero)
        {
            return;
        }

        var style = GetWindowLong(handle, GwlExstyle) | ExToolwindow;
        _ = SetWindowLong(handle, GwlExstyle, style);
        SetWindowPos(handle, IntPtr.Zero, 0, 0, 0, 0, SwpNosize | SwpNozorder | SwpNoactivate);
    }

    private void OnPreviewKeyDown(object sender, KeyEventArgs e)
    {
        switch (e.Key)
        {
            case Key.Escape:
                _viewModel.CloseCommand.Execute(null);
                e.Handled = true;
                break;

            case Key.Enter:
                e.Handled = true;

                // Launching steals the focus; do not treat that as "user clicked away".
                _deactivationAllowedAt = DateTime.UtcNow + DeactivationGrace;

                if (Keyboard.Modifiers == ModifierKeys.Control)
                {
                    _viewModel.OpenFolderCommand.Execute(null);
                }
                else
                {
                    _viewModel.ActivateCommand.Execute(null);
                }

                break;

            case Key.C when Keyboard.Modifiers == (ModifierKeys.Control | ModifierKeys.Shift):
                e.Handled = true;
                _viewModel.CopyPathCommand.Execute(null);
                break;

            case Key.Down:
                MoveSelection(1);
                e.Handled = true;
                break;

            case Key.Up:
                MoveSelection(-1);
                e.Handled = true;
                break;

            case Key.PageDown:
                MoveSelection(5);
                e.Handled = true;
                break;

            case Key.PageUp:
                MoveSelection(-5);
                e.Handled = true;
                break;
        }
    }

    private void MoveSelection(int delta)
    {
        var count = _viewModel.Results.Count;
        if (count == 0)
        {
            return;
        }

        var next = _viewModel.SelectedIndex + delta;
        _viewModel.SelectedIndex = Math.Clamp(next, 0, count - 1);
    }

    private void OnDeactivated()
    {
        if (_ignoreDeactivation)
        {
            _logger?.LogDebug("Palette deactivated but ignored (in action).");
            return;
        }

        if (DateTime.UtcNow < _deactivationAllowedAt)
        {
            _logger?.LogDebug("Palette deactivated during the grace period; ignored.");
            return;
        }

        var foreground = GetForegroundWindow();

        // foreground == 0 means no window owns the foreground at all (for example the shell
        // is resetting the focus). That is not "the user clicked somewhere else".
        if (foreground == IntPtr.Zero)
        {
            _logger?.LogDebug("Palette deactivated but no window owns the foreground; kept open.");
            return;
        }

        _logger?.LogDebug(
            "Palette deactivated: IsActive={IsActive} foreground={Foreground} handle={Handle}",
            IsActive,
            foreground,
            new WindowInteropHelper(this).Handle);

        HidePalette();
    }

    [DllImport("user32.dll")]
    private static extern int GetWindowLong(IntPtr hWnd, int nIndex);

    [DllImport("user32.dll")]
    private static extern int SetWindowLong(IntPtr hWnd, int nIndex, int dwNewLong);

    [DllImport("user32.dll", SetLastError = true)]
    private static extern bool SetWindowPos(
        IntPtr hWnd,
        IntPtr hWndInsertAfter,
        int x,
        int y,
        int cx,
        int cy,
        uint flags);

    [DllImport("user32.dll")]
    private static extern IntPtr GetForegroundWindow();

    [DllImport("user32.dll")]
    private static extern uint GetWindowThreadProcessId(IntPtr hWnd, IntPtr processId);

    [DllImport("kernel32.dll")]
    private static extern uint GetCurrentThreadId();

    [DllImport("user32.dll")]
    private static extern bool AttachThreadInput(uint idAttach, uint idAttachTo, bool attach);

    [DllImport("user32.dll")]
    private static extern bool SetForegroundWindow(IntPtr hWnd);

    [DllImport("user32.dll")]
    private static extern IntPtr SetFocus(IntPtr hWnd);
}
