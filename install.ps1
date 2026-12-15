param(
  [switch]$Uninstall
)

$ErrorActionPreference = "Stop"
$Repo = "KitiLab/BaneLit"
$PubKey = "RWTqxBkPj/ULpKn0pS3oug1oUPbSAD8MgrbrYwU+zEqRzaf6uM1TrjWU"
$InstallRoot = Join-Path $env:USERPROFILE ".banelit"
$VerifyMode = if ($env:BANELIT_VERIFY) { $env:BANELIT_VERIFY } else { "auto" }

if ($Uninstall -or $env:BANELIT_UNINSTALL -eq "1") {
  if (Test-Path $InstallRoot) {
    Remove-Item -Recurse -Force $InstallRoot
    Write-Host "Removed $InstallRoot"
  } else {
    Write-Host "BaneLit is not installed at $InstallRoot"
  }
  exit 0
}

if (-not [Environment]::Is64BitOperatingSystem) {
  throw "Unsupported Windows architecture (64-bit x86_64 required)"
}
$Target = "windows-amd64"

$HasMinisign = $null -ne (Get-Command minisign -ErrorAction SilentlyContinue)
if (-not $HasMinisign) {
  if ($VerifyMode -eq "strict") {
    throw "'minisign' is required when BANELIT_VERIFY=strict"
  }
  Write-Warning "minisign not found; falling back to SHA256 checksum verification (set BANELIT_VERIFY=strict to require minisign)"
}

if ($env:BANELIT_RELEASE_BASE_URL) {
  $BaseUrl = $env:BANELIT_RELEASE_BASE_URL.TrimEnd("/")
  $Version = if ($env:BANELIT_VERSION) { $env:BANELIT_VERSION } else { "custom" }
} else {
  $Version = $env:BANELIT_VERSION
  if (-not $Version) {
    $Atom = (Invoke-WebRequest -Uri "https://github.com/$Repo/releases.atom" -UseBasicParsing).Content
    $m = [regex]::Match($Atom, 'releases/tag/([^"]+)')
    if (-not $m.Success) {
      throw "No releases found for $Repo"
    }
    $Version = $m.Groups[1].Value
  }
  $BaseUrl = "https://github.com/$Repo/releases/download/$Version"
}

$Archive = "banelit-$Version-$Target.zip"
$TmpDir = Join-Path ([System.IO.Path]::GetTempPath()) ("banelit-install-" + [Guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Path $TmpDir | Out-Null

try {
  $ArchivePath = Join-Path $TmpDir $Archive
  $SumsPath = Join-Path $TmpDir "SHA256SUMS"
  $SigPath = Join-Path $TmpDir "SHA256SUMS.minisig"

  Write-Host "Downloading BaneLit $Version ($Target)..."
  Invoke-WebRequest -Uri "$BaseUrl/$Archive" -OutFile $ArchivePath -UseBasicParsing
  Invoke-WebRequest -Uri "$BaseUrl/SHA256SUMS" -OutFile $SumsPath -UseBasicParsing

  if ($HasMinisign) {
    Invoke-WebRequest -Uri "$BaseUrl/SHA256SUMS.minisig" -OutFile $SigPath -UseBasicParsing
    Write-Host "Verifying minisign signature..."
    & minisign -Vm $SumsPath -P $PubKey | Out-Null
    if ($LASTEXITCODE -ne 0) {
      throw "minisign signature verification failed for SHA256SUMS"
    }
  }

  Write-Host "Verifying SHA256 checksum..."
  $Expected = $null
  foreach ($line in Get-Content $SumsPath) {
    $parts = ($line.Trim() -split "\s+")
    if ($parts.Length -ge 2 -and $parts[1].TrimStart("*") -eq $Archive) {
      $Expected = $parts[0].ToLowerInvariant()
      break
    }
  }
  if (-not $Expected) {
    throw "$Archive not found in SHA256SUMS"
  }
  $Actual = (Get-FileHash -Path $ArchivePath -Algorithm SHA256).Hash.ToLowerInvariant()
  if ($Expected -ne $Actual) {
    throw "Checksum mismatch for $Archive (expected $Expected, got $Actual)"
  }

  $Stage = Join-Path $TmpDir "stage"
  Expand-Archive -Path $ArchivePath -DestinationPath $Stage -Force

  $BinDir = Join-Path $InstallRoot "bin"
  $FontsDir = Join-Path $InstallRoot "fonts"
  New-Item -ItemType Directory -Force -Path $BinDir, $FontsDir | Out-Null
  Copy-Item -Force (Join-Path $Stage "bin\banelit.exe") (Join-Path $BinDir "banelit.exe")
  Copy-Item -Force (Join-Path $Stage "bin\banelit-runtime.exe") (Join-Path $BinDir "banelit-runtime.exe")
  if (Test-Path (Join-Path $Stage "fonts")) {
    Copy-Item -Force (Join-Path $Stage "fonts\*") $FontsDir
  }

  Write-Host "Installed BaneLit $Version to $BinDir"
  Write-Host "Add to PATH:"
  Write-Host "  `$env:PATH = `"$BinDir;`$env:PATH`""
} finally {
  Remove-Item -Recurse -Force $TmpDir -ErrorAction SilentlyContinue
}
