namespace DeskPilot.Core.Services;

/// <summary>
/// Actions exposed by the tray menu. Implemented by the UI layer so that
/// <c>DeskPilot.Shell</c> stays free of WPF window types.
/// </summary>
public interface ITrayCommands
{
    /// <summary>Shows (or focuses) the command palette window.</summary>
    void OpenPalette();

    /// <summary>Shows (or focuses) the rules window.</summary>
    void OpenRules();

    /// <summary>Shows (or focuses) the journal window.</summary>
    void OpenJournal();

    /// <summary>Shows (or focuses) the settings window.</summary>
    void OpenSettings();

    /// <summary>Shows (or focuses) the system customization window.</summary>
    void OpenSystem();

    /// <summary>Stops the application.</summary>
    void Exit();
}
