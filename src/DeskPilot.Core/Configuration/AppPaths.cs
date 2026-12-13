namespace DeskPilot.Core.Configuration;

/// <summary>
/// Resolves the folders DeskPilot is allowed to write to.
/// <para>
/// Installed mode stores everything under <c>%LocalAppData%\DeskPilot</c>. Portable mode
/// (a <c>portable.flag</c> file next to the executable, or the <c>--portable</c> flag) keeps
/// the data in <c>.\data</c> next to the executable instead.
/// </para>
/// </summary>
public sealed class AppPaths
{
    public const string PortableFlagFileName = "portable.flag";
    public const string DataFolderName = "data";
    public const string LogFileName = "app.log";
    public const string InstalledFolderName = "DeskPilot";

    private AppPaths(string applicationDirectory, string dataDirectory, bool isPortable)
    {
        ApplicationDirectory = applicationDirectory;
        DataDirectory = dataDirectory;
        IsPortable = isPortable;
    }

    /// <summary>Directory that holds the executable (or its assemblies).</summary>
    public string ApplicationDirectory { get; }

    /// <summary>Directory for the database, logs and other runtime data.</summary>
    public string DataDirectory { get; }

    /// <summary>Path of <c>app.log</c> inside <see cref="DataDirectory"/>.</summary>
    public string LogFilePath => Path.Combine(DataDirectory, LogFileName);

    /// <summary>True when the data lives next to the executable.</summary>
    public bool IsPortable { get; }

    /// <summary>
    /// Determines the mode and builds the paths. Does not touch the file system.
    /// </summary>
    /// <param name="options">Parsed command line options.</param>
    /// <param name="applicationDirectory">Override for tests; defaults to the assembly directory.</param>
    /// <param name="localApplicationData">Override for tests; defaults to <c>%LocalAppData%</c>.</param>
    public static AppPaths Resolve(
        StartupOptions options,
        string? applicationDirectory = null,
        string? localApplicationData = null)
    {
        ArgumentNullException.ThrowIfNull(options);

        var appDir = applicationDirectory ?? AppContext.BaseDirectory;
        var isPortable = options.Portable || File.Exists(Path.Combine(appDir, PortableFlagFileName));

        var dataDir = isPortable
            ? Path.Combine(appDir, DataFolderName)
            : Path.Combine(
                localApplicationData ?? Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
                InstalledFolderName);

        return new AppPaths(appDir, dataDir, isPortable);
    }

    /// <summary>Creates <see cref="DataDirectory"/> if it does not exist yet.</summary>
    public void EnsureCreated() => Directory.CreateDirectory(DataDirectory);
}
