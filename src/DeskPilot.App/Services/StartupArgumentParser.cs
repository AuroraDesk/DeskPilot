using System.CommandLine;
using DeskPilot.Core.Configuration;

namespace DeskPilot.App.Services;

/// <summary>
/// Parses the command line into <see cref="StartupOptions"/>.
/// </summary>
internal static class StartupArgumentParser
{
    public static StartupOptions Parse(string[] args)
    {
        var portable = new Option<bool>("--portable")
        {
            Description = "Принудительный portable-режим: данные хранятся в папке .\\data рядом с .exe."
        };

        var reset = new Option<bool>("--reset")
        {
            Description = "Сбросить настройки и индекс при запуске."
        };

        var root = new RootCommand("DeskPilot — локальный помощник рабочего стола.");
        root.Add(portable);
        root.Add(reset);

        var options = StartupOptions.Default;
        root.SetAction(parseResult =>
        {
            options = new StartupOptions
            {
                Portable = parseResult.GetValue(portable),
                Reset = parseResult.GetValue(reset)
            };
        });

        root.Parse(args).Invoke();

        return options;
    }
}
