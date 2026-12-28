using Axion.Automation.Mcp.Adapters;
using Axion.Automation.Mcp.Core;
using Axion.Automation.Mcp.Data;
using Axion.Automation.Mcp.Orchestration;
using Microsoft.Extensions.DependencyInjection;
using Microsoft.Extensions.Hosting;
using Microsoft.Extensions.Logging;
using ModelContextProtocol.Server;

var builder = Host.CreateApplicationBuilder(args);

// Strictly route ALL logs to stderr so stdout carries clean MCP STDIO JSON-RPC only.
builder.Logging.ClearProviders();
builder.Logging.AddConsole(options =>
{
    options.LogToStandardErrorThreshold = LogLevel.Trace;
});

builder.Services.AddSingleton<ActionLogger>();
builder.Services.AddSingleton<ScreenshotService>();
builder.Services.AddSingleton<TestReportManager>();
builder.Services.AddSingleton<StaAutomationRunner>();
builder.Services.AddSingleton<AppSessionManager>();
builder.Services.AddSingleton<Win32Adapter>();
builder.Services.AddSingleton<Uia3Adapter>();
builder.Services.AddSingleton<KeyboardMouseFallback>();
builder.Services.AddSingleton<SelectorResolver>();
builder.Services.AddSingleton<AutomationOrchestrator>();
builder.Services.AddSingleton<WorkflowEngine>();
builder.Services.AddSingleton<StateSnapshotStore>();
builder.Services.AddSingleton<SqliteReadOnlyInspector>();

builder.Services
    .AddMcpServer()
    .WithStdioServerTransport()
    .WithToolsFromAssembly();

using var host = builder.Build();
await host.RunAsync();
