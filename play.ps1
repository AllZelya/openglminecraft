<#
    Запускає гру на вибір: C# або Rust.

      .\play.ps1                     меню вибору
      .\play.ps1 rust                одразу Rust-версія
      .\play.ps1 csharp --seed 4242  усі інші аргументи передаються грі
#>
param(
    [string]$Version,
    [Parameter(ValueFromRemainingArguments = $true)]
    [string[]]$GameArgs = @()
)

[Console]::OutputEncoding = [System.Text.Encoding]::UTF8

if (-not $Version) {
    Write-Host ''
    Write-Host '  На чому граємо?'
    Write-Host '    1 - C#   (.NET + OpenTK)'
    Write-Host '    2 - Rust (winit + glow)'
    Write-Host ''
    $Version = Read-Host '  Вибір'
}

switch -Regex ($Version) {
    '^(1|csharp|cs|c#)$' {
        if (-not (Get-Command dotnet -ErrorAction SilentlyContinue)) {
            Write-Host 'Не знайдено .NET SDK 10: https://dotnet.microsoft.com/download'
            exit 1
        }
        & dotnet run -c Release --project (Join-Path $PSScriptRoot 'OpenTKMinecracft.csproj') -- @GameArgs
    }
    '^(2|rust|rs)$' {
        $cargo = 'cargo'
        if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
            # щойно встановлений Rust ще може не бути в PATH цього вікна
            $cargo = Join-Path $env:USERPROFILE '.cargo\bin\cargo.exe'
            if (-not (Test-Path $cargo)) {
                Write-Host 'Не знайдено Rust: https://rustup.rs'
                exit 1
            }
        }
        & $cargo run --release --manifest-path (Join-Path $PSScriptRoot 'rust\Cargo.toml') -- @GameArgs
    }
    default {
        Write-Host "Невідома версія '$Version'. Доступні: csharp, rust."
        exit 1
    }
}
exit $LASTEXITCODE
