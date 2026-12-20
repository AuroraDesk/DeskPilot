using System.CommandLine;
using DeskPilot.Core.Configuration;

namespace DeskPilot.App.Services;

/// <summary>
/// Parses the command line into <see cref="StartupOptions"/>.
/// </summary>
internal static class StartupArgumentParser
{
    /// <summary>
    /// Parses <paramref name="args"/>. When <paramref name="cliTerminated"/> is true, the
    /// command line was already handled by System.CommandLine (<c>--help</c>, <c>--version</c>
    /// or a parse error printed its output and returned an exit code): the caller must exit
    /// without building the application host.
    /// </summary>
    public static StartupOptions Parse(string[] args, out bool cliTerminated)
    {
        var portable = new Option<bool>("--portable")
        {
            Description = "Принудительный portable-режим: данные хранятся в папке .\\data рядом с .exe."
        };

        var reset = new Option<bool>("--reset")
        {
            Description = "Сбросить настройки и индекс при запуске."
        };

        var url = new Option<string>("--url")
        {
            Description = "deskpilot:// URL: deskpilot://, deskpilot://search?q=…, deskpilot://copy?path=…, deskpilot://organize?path=… ."
        };

        var copyPath = new Option<string>("--copy-path")
        {
            Description = "Скопировать путь файла/папки в буфер обмена и выйти."
        };

        var root = new RootCommand("DeskPilot — локальный помощник рабочего стола.");
        root.Add(portable);
        root.Add(reset);
        root.Add(url);
        root.Add(copyPath);

        var options = StartupOptions.Default;
        root.SetAction(parseResult =>
        {
            var urlValue = parseResult.GetValue(url);
            var copyPathValue = parseResult.GetValue(copyPath);

            options = new StartupOptions
            {
                Portable = parseResult.GetValue(portable),
                Reset = parseResult.GetValue(reset),
                CopyPath = copyPathValue,
                Command = urlValue is { } urlRaw
                    ? DeskPilotUrlParser.TryParse(urlRaw) ?? AppCommand.OpenPalette
                    : null
            };
        });

        var parseResult = root.Parse(args);
        var exitCode = parseResult.Invoke();

        // --help / --version / a parse error are handled by System.CommandLine itself. Their
        // action is terminating, so the caller must not start the tray, hotkeys or any window.
        var hasMetaFlag = args.Any(a => a is "--help" or "-h" or "-?" or "--version");
        cliTerminated = hasMetaFlag || parseResult.Errors.Count > 0;

        Environment.ExitCode = exitCode;
        return options;
    }
}