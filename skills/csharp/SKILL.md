---
name: csharp
description: "Write and repair C# and .NET: projects, async, LINQ, nullable, tests, ASP.NET and Unity scripts. Use for .cs and .csproj files, NuGet trouble and Unity C#."
license: MIT
metadata:
  title: C# and .NET
  group: code
  credit: Chuck
  files: "*.cs, *.csproj, *.sln"
  errors: "error cs0, error nu1, unhandled exception. system."
  when: "csharp/dotnet/asp dotnet/aspnet/blazor/nuget/entity framework/efcore/linq query/linq/csproj/wpf/maui/monobehaviour, unity + script/scripts/csharp/nullreferenceexception/prefab/rigidbody, nullreferenceexception"
---

# C# and .NET

## First

`dotnet --list-sdks`, `global.json`, `TargetFramework` in the `.csproj`. The version decides what the language can do. Unity has its own, older one: there no `dotnet`, build in the editor or with `-batchmode -quit -logFile -`.

```
dotnet build -warnaserror
dotnet test
dotnet run --project src/App
dotnet format --verify-no-changes
```

New: `<Nullable>enable</Nullable>`, `<ImplicitUsings>enable</ImplicitUsings>`, `<TreatWarningsAsErrors>true</TreatWarningsAsErrors>`.

## Write it like this

- `record` for data, `required` and `init` instead of constructors with eight arguments, pattern matching (`switch` expressions) instead of chains of `if`.
- Nullable taken seriously: no `!` to silence it; check where it comes in.
- **Async all the way**: never `.Result` or `.Wait()` (it locks up), no `async void` but for event handlers, hand the `CancellationToken` on.
- `await using` / `using` for everything with `Dispose`. **One `HttpClient`** for all (or `IHttpClientFactory`).
- LINQ runs when it is read, and each time again: `ToList()` where it is used twice. With Entity Framework look at the SQL (`ToQueryString()`), `AsNoTracking()` for reading, `Include` against a hundred small queries.
- Money `decimal`; times `DateTimeOffset` in UTC; comparing text with `StringComparison.Ordinal…`; output for machines with `CultureInfo.InvariantCulture` (else 1.5 becomes "1,5").
- Exceptions: catch what you can do something about, go on with `throw;`, not `throw ex;`.

## ASP.NET

Minimal API for small things. Services: *singleton* must not hold a *scoped* one (DbContext). Secrets with `dotnet user-secrets` and the environment, not in `appsettings.json`. Validate what comes in; errors as `ProblemDetails`. Tests with `WebApplicationFactory`.

## Unity

- *NullReferenceException*: not set in the Inspector, or asked for in `Awake` before the other one was ready. `[SerializeField] private`, `TryGetComponent`.
- Physics in `FixedUpdate`, input in `Update`, `Time.deltaTime` for movement.
- Nothing per frame that makes garbage: `GetComponent`, `Find`, text put together, LINQ. Keep it once; reuse bullets.
- `== null` of a destroyed object is Unity's own: `?.` and `??` don't see it.
- Coroutines end with their object; `.meta` files belong into git.

## Trouble

- `CS0246` type not found: package or `using` missing, wrong framework. `NU1…`: versions quarrel: `dotnet list package --include-transitive`, `Directory.Packages.props`.
- "Works in Debug only": order of threads, or something in an `Assert`.
- Leftovers: delete `bin` and `obj`, once. Look inside a running one: `dotnet-counters`, `dotnet-trace`, `dotnet-dump`.
