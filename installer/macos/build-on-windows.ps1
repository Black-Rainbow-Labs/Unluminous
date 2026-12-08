<#
.SYNOPSIS
    Builds, signs and notarises Unluminous.app on the Windows machine.

.DESCRIPTION
    `installer/macos/build.sh` does this on a Mac and still does. This is the
    same bundle without one (task-1995). Every Apple program it used has a
    replacement that runs here:

        lipo        -> rcodesign macho-universal-create
        codesign    -> rcodesign sign, which signs a bundle recursively and
                       writes its _CodeSignature/CodeResources
        notarytool  -> rcodesign notary-submit
        stapler     -> rcodesign staple
        iconutil    -> not needed; installer/icon/unluminous.icns is committed
        plutil      -> .NET's XML reader, which is what the lint was for

    THE ONE THING THIS MACHINE CANNOT SUPPLY BY ITSELF: THE macOS SDK

    Unluminous is a windowed application. The link line asks for `-lobjc` and for
    ApplicationServices, AppKit, Carbon, CoreGraphics, CoreVideo, Foundation,
    CoreFoundation, Metal, QuartzCore, Security and WebKit. zig ships a stub for
    `libSystem` and for nothing else, so the link stops at the first of them:

        error: unable to find dynamic system library 'objc' using strategy
        'paths_first'

    measured here on 2026-09-19. Those stubs come from Apple's SDK, which is in
    Xcode and in the Command Line Tools. **Apple's licence for it says Apple-
    branded hardware**, so whether a copy may sit on this machine is a decision
    for the person who accepted that licence, not one a script should make
    quietly. This script therefore never downloads an SDK: it looks for one, and
    says exactly what is missing when there is none.

    Point it at one with -Sdk, with $env:SDKROOT, or by putting it at
    tools/cross/sdk/MacOSX.sdk. On a Mac it is at
    /Library/Developer/CommandLineTools/SDKs/MacOSX.sdk, or inside Xcode at
    Contents/Developer/Platforms/MacOSX.platform/Developer/SDKs/MacOSX.sdk; the
    whole directory is copied, and about 1.5 GB of it is frameworks.

    `unluminous-cli` needs none of this. It links no framework and cross compiles
    here with no SDK at all, which -CliOnly does.

    WHAT IS DELIVERED, AND WHY IT IS A .zip RATHER THAN A .dmg

    A `.dmg` holds an HFS+ filesystem, and writing one needs `hdiutil` or a
    reimplementation of that filesystem; rcodesign signs a disk image but does
    not create one. A zipped bundle is the other container Apple's notary
    accepts, and the ticket is stapled to the **application** inside it rather
    than to the zip, so what a person ends up running carries its own ticket and
    opens with no network. `installer/macos/build.sh` still writes the .dmg on a
    Mac; this writes releases/Unluminous-<version>-macos.zip.

.PARAMETER Version
    The version the bundle claims. Defaults to the workspace version.

.PARAMETER Sdk
    The macOS SDK directory.

.PARAMETER SkipBuild
    Assemble, sign and package what is already built.

.PARAMETER CliOnly
    Build only `unluminous-cli`, which needs no SDK. For checking that the macOS
    cross toolchain still works on a machine with no SDK on it.

.PARAMETER SelfSigned
    Sign with a certificate generated on the spot. Proves every step except the
    two that are about Apple's opinion of the certificate.

.PARAMETER Notarize
    Submit the zip to Apple, wait, and staple the ticket to the bundle.

.PARAMETER Preflight
    Say whether a macOS build could run here, and exit. Nothing is built and nothing is written.
    `tools/release.ps1` asks this before it bumps the version, so that a release either includes
    macOS or says at the start why it does not - rather than finding out after the tag is pushed.
    Exit code 0 means it could run; 1 means it could not, and the reason is on stdout.

.EXAMPLE
    pwsh installer\macos\build-on-windows.ps1 -CliOnly
    pwsh installer\macos\build-on-windows.ps1 -Sdk J:\mac-sdk\MacOSX.sdk -Notarize
#>
[CmdletBinding()]
param(
    [string] $Version,
    [string] $Sdk,
    [switch] $SkipBuild,
    [switch] $CliOnly,
    [switch] $SelfSigned,
    [switch] $Notarize,
    [switch] $Preflight
)

$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$crossBin = Join-Path $repo 'tools/cross/bin'
$rcodesign = Join-Path $crossBin 'rcodesign.exe'
$cargoZigbuild = Join-Path $crossBin 'cargo-zigbuild.exe'
$zigDir = Join-Path $crossBin 'zig'
$dist = Join-Path $repo 'installer/dist'
$app = Join-Path $dist 'Unluminous.app'
$releases = Join-Path $repo 'releases'

# The two Mach-O files inside Contents/MacOS. `unluminous-cli` is signed first and
# the bundle is signed round it: codesign, and rcodesign after it, treat a second
# binary in Contents/MacOS as a nested entity, and an unsigned one inside a
# signed bundle is what makes a verification fail on a bundle that looked fine.
$programs = @(
    @{ Package = 'unluminous-app'; Bin = 'unluminous' },
    @{ Package = 'unluminous-cli'; Bin = 'unluminous-cli' }
)

$appleTargets = @('aarch64-apple-darwin', 'x86_64-apple-darwin')

# `task-3331`. The Tasks board's two programs, which `installer/macos/build.sh` puts in Contents/MacOS beside the
# editor (`task-3325`) so the "Phone and tablet" steps of Set Up Unluminous can register them with launchd. They
# are built from the sibling checkout `agent-tasks-service`; a release cut on this PC would otherwise ship a
# bundle whose setup dialog says the board is not part of this build. Empty when no checkout is found.
$boardPrograms = @('tasks-api', 'pty-daemon')
$boardRepo = @($env:AGENT_TASKS_SERVICE, (Join-Path $repo '..\agent-tasks-service')) |
    Where-Object { $_ -and (Test-Path -LiteralPath (Join-Path $_ 'Cargo.toml')) } | Select-Object -First 1
if (-not $boardRepo) {
    # A ticket worktree is under the main checkout's .claude\worktrees, so the sibling is beside the main checkout.
    $commonDir = & git -C $repo rev-parse --path-format=absolute --git-common-dir 2>$null
    if ($LASTEXITCODE -eq 0 -and $commonDir) {
        $candidate = Join-Path (Split-Path -Parent $commonDir) '..\agent-tasks-service'
        if (Test-Path -LiteralPath (Join-Path $candidate 'Cargo.toml')) { $boardRepo = $candidate }
    }
}
$boardBuilt = $false

function Invoke-Rcodesign {
    <#
    .SYNOPSIS
        Runs rcodesign and throws if it failed, so no step is skipped silently.

    .PARAMETER Arguments
        The whole command line.

    .PARAMETER Quiet
        Discard its output.
    #>
    param([string[]] $Arguments, [switch] $Quiet)
    if ($Quiet) { & $rcodesign @Arguments *> $null } else { & $rcodesign @Arguments }
    if ($LASTEXITCODE -ne 0) { throw "rcodesign $($Arguments[0]) failed with $LASTEXITCODE" }
}

function Get-CargoTargetDir {
    <#
    .SYNOPSIS
        Where cargo puts its output, honouring CARGO_TARGET_DIR.

    .DESCRIPTION
        Two Apple architectures of a windowed application is tens of gigabytes
        of intermediate objects. Reading the variable rather than assuming
        <repo>/target is what lets that sit on another drive.
    #>
    if ($env:CARGO_TARGET_DIR) { return $env:CARGO_TARGET_DIR }
    return (Join-Path $repo 'target')
}

function Get-WorkspaceVersion {
    <#
    .SYNOPSIS
        Reads the version out of Cargo.toml's [workspace.package], which is the
        one place it is written down.
    #>
    $manifest = Get-Content -Path (Join-Path $repo 'Cargo.toml') -Raw
    if ($manifest -match '(?ms)\[workspace\.package\].*?version\s*=\s*"([^"]+)"') { return $Matches[1] }
    throw 'Cargo.toml does not declare [workspace.package] version'
}

function Resolve-Sdk {
    <#
    .SYNOPSIS
        Finds the macOS SDK, or explains precisely what is missing.

    .DESCRIPTION
        The message is long on purpose. A release that stops here stops because
        of a licence decision and a 1.5 GB copy, and "SDK not found" would send
        the reader to a search engine for both.
    #>
    foreach ($candidate in @($Sdk, $env:SDKROOT, (Join-Path $repo 'tools/cross/sdk/MacOSX.sdk'))) {
        if ($candidate -and (Test-Path -LiteralPath $candidate)) {
            if (-not (Test-Path -LiteralPath (Join-Path $candidate 'System/Library/Frameworks/AppKit.framework'))) {
                throw "$candidate does not hold System/Library/Frameworks/AppKit.framework, so it is not a macOS SDK"
            }
            return (Resolve-Path -LiteralPath $candidate).Path
        }
    }
    throw @"
No macOS SDK. Unluminous links AppKit, Metal, QuartzCore, WebKit and eight more
frameworks, and zig ships a stub for libSystem and nothing else, so the link
stops at `-lobjc` before it reaches any of them.

Copy one from a Mac:
  /Library/Developer/CommandLineTools/SDKs/MacOSX.sdk
  or <Xcode>/Contents/Developer/Platforms/MacOSX.platform/Developer/SDKs/MacOSX.sdk

and put it at tools/cross/sdk/MacOSX.sdk, or name it with -Sdk or `$env:SDKROOT.

Apple's licence for that SDK says Apple-branded hardware, so whether a copy
belongs on this machine is a decision for whoever accepted it. Nothing here
downloads one.

-CliOnly builds unluminous-cli, which links no framework and needs no SDK.
"@
}

function Get-AppleTargetDir {
    <#
    .SYNOPSIS
        The target directory one Apple architecture builds into: its own, under
        the cargo target directory.

    .DESCRIPTION
        `task-2240`. Cargo holds a lock on a target directory for the whole of
        a build, and a cross build writes its build scripts and procedural
        macros into the same `release` folder the Windows build uses. So the two
        architectures, and the Windows build beside them, waited for each other
        when they shared one, and three of them started at once took 507 s
        against 383 s one after another. In a directory each they took 210 s,
        all three at once on 80% of the processors.

    .PARAMETER Target
        The triple.
    #>
    param([string] $Target)
    return (Join-Path (Get-CargoTargetDir) "mac-$Target")
}

function Build-AppleTargets {
    <#
    .SYNOPSIS
        Cross compiles every Apple architecture at once, each with zig as the
        linker and each in its own target directory, and throws if any failed.

    .DESCRIPTION
        One process per architecture, started together and waited for
        together, because most of a build after an ordinary change is the one
        `unluminous-app` crate, which keeps about half of the processors busy
        on its own. Two of them side by side fill the rest. Their output
        reaches this console interleaved; every line cargo prints names its
        crate, and a failure names its triple below.

        -headerpad_max_install_names reserves room for the code signature load
        command. A Mach-O linked by zig for x86-64 has neither the command nor
        space to add one, and rcodesign then refuses it. It is given as
        CARGO_TARGET_<TRIPLE>_RUSTFLAGS, which is the environment form of the
        `target.<triple>.rustflags` setting this used to pass with --config.

    .PARAMETER Targets
        The triples.

    .PARAMETER SdkRoot
        The macOS SDK, or an empty string when only the CLI is being built.
    #>
    param([string[]] $Targets, [string] $SdkRoot)

    if (-not (Test-Path -LiteralPath $cargoZigbuild)) {
        throw 'cargo-zigbuild is missing. Run: pwsh tools/cross/fetch-toolchain.ps1'
    }
    $packages = if ($CliOnly) {
        @('-p', 'unluminous-cli', '--bin', 'unluminous-cli')
    } else {
        @('-p', 'unluminous-app', '--bin', 'unluminous', '-p', 'unluminous-cli', '--bin', 'unluminous-cli')
    }

    # **Each architecture writes a log of its own, starts after the one before it has begun compiling, and is
    # started again when it failed on a file another build held (`task-2312`).** cargo-zigbuild writes shared files
    # under `%LOCALAPPDATA%\cargo-zigbuild\<version>` when it starts, and two starts together can collide on them.
    # 1.3.0's first release lost the aarch64 build that way, with `os error 32` on its first line, and the whole
    # release was started again from the beginning.
    $logs = Join-Path $repo '_agent_output\release-logs'
    New-Item -ItemType Directory -Force -Path $logs | Out-Null
    $builds = @()
    foreach ($target in $Targets) {
        $build = [pscustomobject]@{ Target = $target; Log = (Join-Path $logs "zigbuild-$target.log"); Process = $null; Tries = 0 }
        Start-AppleBuild $build $packages $SdkRoot
        Wait-UntilCompiling $build
        $builds += $build
    }
    $failed = @()
    foreach ($build in $builds) {
        while ($true) {
            $build.Process.WaitForExit()
            if ($build.Process.ExitCode -eq 0) { break }
            $text = Get-Content -LiteralPath $build.Log -Raw -ErrorAction SilentlyContinue
            if ($build.Tries -lt 3 -and $text -match $TransientBuildFailure) {
                Write-Host "==> $($build.Target) failed on something another process held ($($Matches[0])), so it is started again"
                Start-Sleep -Seconds 5
                Start-AppleBuild $build $packages $SdkRoot
                continue
            }
            Get-Content -LiteralPath $build.Log -ErrorAction SilentlyContinue |
                Where-Object { $_ -notmatch '^\s+(Compiling|Checking|Fresh|Blocking)\b' } |
                Select-Object -Last 40 | ForEach-Object { Write-Host "  $_" }
            $failed += "$($build.Target) with $($build.Process.ExitCode) (log: $($build.Log))"
            break
        }
    }
    if ($failed.Count -gt 0) { throw "cargo-zigbuild failed for $($failed -join ', ')" }
}

# The failures that come from another process holding a file rather than from the code. A build that fails
# with one of these is started again; any other failure is reported at once.
$TransientBuildFailure = 'os error 32|being used by another process|os error 33|The process cannot access the file'

function Start-AppleBuild {
    <#
    .SYNOPSIS
        Starts one architecture's cargo-zigbuild, its output written to its own log.

    .PARAMETER Build
        The build: its triple, its log and the try it is on, which this counts.

    .PARAMETER Packages
        The cargo package and binary arguments.

    .PARAMETER SdkRoot
        The macOS SDK, or an empty string.
    #>
    param($Build, [string[]] $Packages, [string] $SdkRoot)
    $target = $Build.Target
    $arguments = @('zigbuild', '--manifest-path', (Join-Path $repo 'Cargo.toml'), '--release', '--locked', '--target', $target) + $Packages
    # Through cmd for the redirection, because a ProcessStartInfo that redirects has to be read while it runs.
    $line = '"' + $cargoZigbuild + '" ' + (($arguments | ForEach-Object { '"' + $_ + '"' }) -join ' ') + ' > "' + $Build.Log + '" 2>&1'
    $start = [System.Diagnostics.ProcessStartInfo]::new($env:ComSpec)
    # One string rather than ArgumentList, which escapes every quote and leaves cmd a line it cannot read.
    $start.Arguments = '/d /s /c "' + $line + '"'
    $start.UseShellExecute = $false
    $start.Environment['PATH'] = "$zigDir;$env:PATH"
    $start.Environment['CARGO_TARGET_DIR'] = Get-AppleTargetDir $target
    $start.Environment["CARGO_TARGET_$($target.ToUpperInvariant().Replace('-', '_'))_RUSTFLAGS"] = '-C link-arg=-Wl,-headerpad_max_install_names'
    if ($SdkRoot) { $start.Environment['SDKROOT'] = $SdkRoot }
    $Build.Tries += 1
    Write-Host "==> $target, into $(Get-AppleTargetDir $target), try $($Build.Tries), log $($Build.Log)"
    $Build.Process = [System.Diagnostics.Process]::Start($start)
    $null = $Build.Process.Handle
}

function Wait-UntilCompiling {
    <#
    .SYNOPSIS
        Waits, for at most 30 seconds, until a build has got past cargo-zigbuild's own start.

    .DESCRIPTION
        cargo-zigbuild writes its shared files before cargo prints its first line, so a line from cargo means
        the next architecture can start without colliding with this one.

    .PARAMETER Build
        The build that was just started.
    #>
    param($Build)
    $until = (Get-Date).AddSeconds(30)
    while ((Get-Date) -lt $until -and -not $Build.Process.HasExited) {
        $text = Get-Content -LiteralPath $Build.Log -Raw -ErrorAction SilentlyContinue
        if ($text -match '(Compiling|Fresh|Finished|Updating|Downloaded)') { return }
        Start-Sleep -Milliseconds 500
    }
}

function Build-BoardForApple {
    <#
    .SYNOPSIS
        Builds the Tasks board's two programs for both Apple architectures from agent-tasks-service.

    .DESCRIPTION
        `task-3331`. One architecture after the other, each into a target directory of its own beside the
        editor's, because the board is a small build next to the editor and needs no SDK: it uses rustls with
        ring and links no framework. Its output goes to `_agent_output/release-logs/zigbuild-board-<triple>.log`.
    #>
    $logs = Join-Path $repo '_agent_output\release-logs'
    New-Item -ItemType Directory -Force -Path $logs | Out-Null
    foreach ($target in $appleTargets) {
        $log = Join-Path $logs "zigbuild-board-$target.log"
        Write-Host "==> the Tasks board for $target, log $log"
        $env:CARGO_TARGET_DIR = Get-AppleBoardTargetDir $target
        # Room for the code signature load command, which a Mach-O linked by zig for x86-64 otherwise lacks;
        # Start-AppleBuild says why.
        $rustflags = "CARGO_TARGET_$($target.ToUpperInvariant().Replace('-', '_'))_RUSTFLAGS"
        Set-Item -Path "Env:$rustflags" -Value '-C link-arg=-Wl,-headerpad_max_install_names'
        $keptSdk = $env:SDKROOT
        if ($sdkRoot) { $env:SDKROOT = $sdkRoot }
        $keptPath = $env:PATH
        $env:PATH = "$zigDir;$env:PATH"
        try {
            & $cargoZigbuild zigbuild --manifest-path (Join-Path $boardRepo 'Cargo.toml') --release --target $target `
                -p tasks-api --bin tasks-api -p pty-daemon --bin pty-daemon *> $log
            if ($LASTEXITCODE -ne 0) {
                Get-Content -LiteralPath $log | Select-Object -Last 30 | ForEach-Object { Write-Host "  $_" }
                throw "building the Tasks board for $target failed (log: $log)"
            }
        } finally {
            $env:PATH = $keptPath
            Remove-Item Env:CARGO_TARGET_DIR -ErrorAction SilentlyContinue
            Remove-Item "Env:$rustflags" -ErrorAction SilentlyContinue
            $env:SDKROOT = $keptSdk
        }
    }
}

function Get-AppleBoardTargetDir {
    <#
    .SYNOPSIS
        The target directory the Tasks board builds into for one Apple architecture.
    #>
    param([string] $Target)
    return (Join-Path (Get-CargoTargetDir) "mac-board-$Target")
}

function New-UniversalBinary {
    <#
    .SYNOPSIS
        Joins the two architectures of one program and checks both slices are
        in the result.

    .DESCRIPTION
        A universal binary with one slice runs on the machine that made it and
        on half the Macs that download it, so the check is what makes this
        different from "the command exited 0".

    .PARAMETER Name
        The program's file name.

    .PARAMETER Into
        The directory to write it to.

    .PARAMETER Board
        The program is one of the Tasks board's, built by Build-BoardForApple.
    #>
    param([string] $Name, [string] $Into, [switch] $Board)

    $slices = $appleTargets | ForEach-Object {
        $dir = if ($Board) { Get-AppleBoardTargetDir $_ } else { Get-AppleTargetDir $_ }
        Join-Path $dir "$_/release/$Name"
    }
    foreach ($slice in $slices) {
        if (-not (Test-Path -LiteralPath $slice)) { throw "the build did not produce $slice" }
    }
    $output = Join-Path $Into $Name
    Invoke-Rcodesign -Quiet -Arguments (@('macho-universal-create', '--output', $output) + $slices)

    $seen = @()
    foreach ($index in 0, 1) {
        $header = & $rcodesign extract macho-header --universal-index $index $output 2>&1
        if ($LASTEXITCODE -ne 0) { throw "$output has no slice at index $index" }
        $seen += ($header | Select-String -Pattern 'cputype: (\d+)').Matches.Groups[1].Value
    }
    # 16777228 is arm64 and 16777223 is x86-64, as Mach-O numbers them.
    foreach ($wanted in '16777228', '16777223') {
        if ($seen -notcontains $wanted) { throw "$output is missing the cputype $wanted slice" }
    }
    return $output
}

function New-AppBundle {
    <#
    .SYNOPSIS
        Assembles Unluminous.app: the two programs, the icon, the manifest and
        PkgInfo.

    .DESCRIPTION
        The same layout build.sh writes, because a bundle built here and one
        built on a Mac have to be the same application. The icon is the
        committed installer/icon/unluminous.icns rather than one drawn by
        iconutil, which build.sh already falls back to on a machine without it.

    .PARAMETER Version
        The version written into Info.plist.
    #>
    param([string] $Version)

    if (Test-Path -LiteralPath $app) { Remove-Item -LiteralPath $app -Recurse -Force -Confirm:$false }
    $macos = Join-Path $app 'Contents/MacOS'
    $resources = Join-Path $app 'Contents/Resources'
    New-Item -ItemType Directory -Force -Path $macos, $resources | Out-Null

    foreach ($program in $programs) {
        New-UniversalBinary -Name $program.Bin -Into $macos | Out-Null
    }
    if ($boardBuilt) {
        foreach ($name in $boardPrograms) {
            New-UniversalBinary -Name $name -Into $macos -Board | Out-Null
        }
    }

    Copy-Item -LiteralPath (Join-Path $repo 'installer/icon/unluminous.icns') `
        -Destination (Join-Path $resources 'Unluminous.icns') -Force

    # `task-2306`. The speech model and ONNX Runtime ship in the bundle, where
    # `unluminous_voice::install::packaged_beside` looks: the model under Resources and the
    # library in Frameworks, because a Mach-O outside the places Apple expects code is a
    # bundle notarisation refuses.
    $model = Join-Path $resources 'voice/models/moonshine-base'
    $frameworks = Join-Path $app 'Contents/Frameworks'
    New-Item -ItemType Directory -Force -Path $model, $frameworks | Out-Null
    Copy-Item -Path (Join-Path $voiceDir 'models/moonshine-base/*') -Destination $model -Force
    Copy-Item -LiteralPath (Join-Path $voiceDir 'runtime/libonnxruntime.dylib') `
        -Destination (Join-Path $frameworks 'libonnxruntime.dylib') -Force

    $plist = (Get-Content -Path (Join-Path $PSScriptRoot 'Info.plist') -Raw).Replace('__VERSION__', $Version)
    $plistPath = Join-Path $app 'Contents/Info.plist'
    [System.IO.File]::WriteAllText($plistPath, $plist)
    # What plutil -lint did on the Mac: refuse a manifest that is not
    # well-formed XML, here rather than when the application will not start.
    $document = New-Object System.Xml.XmlDocument
    $document.XmlResolver = $null
    $document.Load($plistPath)

    [System.IO.File]::WriteAllText((Join-Path $app 'Contents/PkgInfo'), 'APPL????')
    return $app
}

function Unprotect-Secret {
    <#
    .SYNOPSIS
        Reads a file sealed with DPAPI under this Windows account.

    .DESCRIPTION
        `ConvertFrom-SecureString` is what wrote it, and it encrypts under one
        Windows account, so the file on disk is worthless on another machine or
        to another user and there is no key of its own to keep somewhere else.
        Seal one with:

            "text" | ConvertTo-SecureString -AsPlainText -Force |
                ConvertFrom-SecureString | Set-Content -NoNewline <path>

    .PARAMETER Path
        The sealed file.
    #>
    param([string] $Path)
    $secure = Get-Content -Path $Path -Raw | ConvertTo-SecureString
    return [System.Net.NetworkCredential]::new('', $secure).Password
}

function New-SigningSession {
    <#
    .SYNOPSIS
        Works out how to sign, and returns the rcodesign arguments plus whatever
        has to be deleted afterwards.

    .DESCRIPTION
        There is no keychain on Windows, so CODESIGN_IDENTITY - a keychain
        identity name - cannot be used here. What takes its place is a .p12,
        which is what a Mac's Keychain Access exports an identity as, named by
        CODESIGN_P12 in the same installer/macos/notarize.env the rest of the
        credentials already live in.

        CODESIGN_P12_PASSWORD_FILE is preferred and holds the password sealed
        with DPAPI, which encrypts under this Windows account, so the file is
        worthless on another machine. CODESIGN_P12_PASSWORD is the plain
        alternative for a one-off run.
    #>
    $scratch = if (Test-Path -LiteralPath 'R:\') { 'R:\unluminous-release' } else { Join-Path $env:TEMP 'unluminous-release' }
    New-Item -ItemType Directory -Force -Path $scratch | Out-Null
    $stamp = [guid]::NewGuid().ToString('N')

    if ($SelfSigned) {
        $pem = Join-Path $scratch "selfsigned-$stamp.pem"
        Invoke-Rcodesign -Quiet -Arguments @(
            'generate-self-signed-certificate', '--algorithm', 'rsa',
            '--profile', 'developer-id-application', '--team-id', 'SELFSIGNED',
            '--person-name', 'Unluminous self-signed build', '--validity-days', '30',
            '--pem-unified-file', $pem)
        return [pscustomobject]@{ Arguments = @('--pem-file', $pem); Scratch = @($pem); Kind = 'self-signed' }
    }

    # The certificate signing request route: a private key sealed with DPAPI and the .cer Apple
    # issued from its request. This is what a machine that has never had a Mac ends up with, because
    # inillucent's packaging/macos/new-apple-csr.ps1 writes the key here and the certificate comes
    # from a browser. A .p12 exported from a Mac's keychain is the other route and is tried after it.
    if ($env:CODESIGN_KEY_SEALED -and $env:CODESIGN_CERT) {
        foreach ($needed in $env:CODESIGN_KEY_SEALED, $env:CODESIGN_CERT) {
            if (-not (Test-Path -LiteralPath $needed)) { throw "$needed is not there" }
        }
        $keyFile = Join-Path $scratch "key-$stamp.pem"
        Set-Content -Path $keyFile -Value (Unprotect-Secret -Path $env:CODESIGN_KEY_SEALED) -NoNewline
        return [pscustomobject]@{
            Arguments = @('--pem-file', $keyFile, '--certificate-der-file', $env:CODESIGN_CERT)
            Scratch   = @($keyFile)
            Kind      = 'Developer ID'
        }
    }

    if (-not $env:CODESIGN_P12) {
        throw 'Neither CODESIGN_KEY_SEALED with CODESIGN_CERT nor CODESIGN_P12 is set, so there is no Developer ID identity to sign with. installer/macos/notarize.env is where they belong, and installer/README.md says where each comes from. Or pass -SelfSigned to prove the pipeline.'
    }
    if (-not (Test-Path -LiteralPath $env:CODESIGN_P12)) { throw "CODESIGN_P12 points at $($env:CODESIGN_P12), which is not there" }

    $passwordFile = Join-Path $scratch "p12-$stamp.txt"
    if ($env:CODESIGN_P12_PASSWORD_FILE) {
        $secure = Get-Content -Path $env:CODESIGN_P12_PASSWORD_FILE -Raw | ConvertTo-SecureString
        Set-Content -Path $passwordFile -Value ([System.Net.NetworkCredential]::new('', $secure).Password) -NoNewline
    } elseif ($null -ne $env:CODESIGN_P12_PASSWORD) {
        Set-Content -Path $passwordFile -Value $env:CODESIGN_P12_PASSWORD -NoNewline
    } else {
        throw 'CODESIGN_P12 is set but neither CODESIGN_P12_PASSWORD_FILE nor CODESIGN_P12_PASSWORD is.'
    }
    return [pscustomobject]@{
        Arguments = @('--p12-file', $env:CODESIGN_P12, '--p12-password-file', $passwordFile)
        Scratch   = @($passwordFile)
        Kind      = 'Developer ID'
    }
}

function Remove-SigningSession {
    <#
    .SYNOPSIS
        Deletes whatever New-SigningSession unsealed or generated.

    .PARAMETER Session
        The object it returned; a null session is accepted.
    #>
    param([object] $Session)
    if ($null -eq $Session) { return }
    foreach ($path in $Session.Scratch) {
        if (Test-Path -LiteralPath $path) { Remove-Item -LiteralPath $path -Force -Confirm:$false }
    }
}

function Invoke-BundleSigning {
    <#
    .SYNOPSIS
        Signs the nested binary, then the bundle, and reads both back.

    .DESCRIPTION
        The hardened runtime is set at every level including a self-signed one.
        Notarising requires it, and an application that breaks under it breaks
        whether the signature is real or not, so it is the self-signed build
        that finds out rather than the first real one.

    .PARAMETER Session
        The signing identity's rcodesign arguments.
    #>
    param([object] $Session)

    # Both are signed with `Unluminous.entitlements`, which lets them load the ONNX Runtime the code index
    # embeds with. The file says why; `build.sh` passes the same file.
    #
    # **The path is given as `@main:<path>`.** rcodesign reads `<scope>:<value>` and splits at the first
    # colon, so a bare `C:\...` path is read as the scope `C` and the entitlements are applied to nothing,
    # with no error. 0.84.5 shipped that way: both programs were signed and notarised with no entitlements
    # at all. A bare `main:` does not work either, because rcodesign reads it as a path called `main`.
    $entitlements = '@main:' + (Join-Path $PSScriptRoot 'Unluminous.entitlements')
    # `task-2306`. ONNX Runtime comes signed by Microsoft, and every Mach-O in a notarised bundle has to
    # carry this team's Developer ID signature, so it is signed on its own first, the way
    # unluminous-cli is. It takes no entitlements: those belong to the programs that load it.
    Invoke-Rcodesign -Quiet -Arguments (@('sign') + $Session.Arguments + @(
            '--binary-identifier', 'libonnxruntime', '--code-signature-flags', 'runtime',
            (Join-Path $app 'Contents/Frameworks/libonnxruntime.dylib')))
    Invoke-Rcodesign -Quiet -Arguments (@('sign') + $Session.Arguments + @(
            '--binary-identifier', 'unluminous-cli', '--code-signature-flags', 'runtime',
            '--entitlements-xml-file', $entitlements,
            (Join-Path $app 'Contents/MacOS/unluminous-cli')))
    # `task-3331`. The Tasks board's programs are nested Mach-O files too, signed with the same entitlements
    # `build.sh` gives them.
    $board = if ($boardBuilt) { $boardPrograms } else { @() }
    foreach ($name in $board) {
        Invoke-Rcodesign -Quiet -Arguments (@('sign') + $Session.Arguments + @(
                '--binary-identifier', $name, '--code-signature-flags', 'runtime',
                '--entitlements-xml-file', $entitlements,
                (Join-Path $app "Contents/MacOS/$name")))
    }
    Invoke-Rcodesign -Quiet -Arguments (@('sign') + $Session.Arguments + @(
            '--code-signature-flags', 'runtime', '--entitlements-xml-file', $entitlements, $app))

    $info = & $rcodesign print-signature-info $app 2>&1
    if ($LASTEXITCODE -ne 0) { throw 'the signed bundle has no readable signature' }
    if (-not (Test-Path -LiteralPath (Join-Path $app 'Contents/_CodeSignature/CodeResources'))) {
        throw 'the bundle carries no _CodeSignature/CodeResources, so nothing sealed its resources'
    }
    # Two programs, two architectures each, and every one of the four needs the
    # hardened runtime: notarisation refuses a submission without it, and it
    # names the file rather than the flag when it does.
    $runtime = ($info | Select-String -Pattern 'CodeSignatureFlags\(RUNTIME\)').Count
    if ($runtime -lt 4) { throw "only $runtime of the four signatures carry the hardened runtime flag" }
    # And every one of the four carries the entitlement, because rcodesign says nothing when an
    # entitlements file is applied to nothing. Each signature prints the key twice, once in the XML
    # entitlements and once in the DER ones.
    $entitled = ($info | Select-String -SimpleMatch 'com.apple.security.cs.disable-library-validation').Count
    if ($entitled -lt 8) { throw "only $entitled of the eight entitlement entries the four signatures need are there" }

    # `rcodesign verify` reads a Mach-O and refuses a bundle path, so each
    # binary is verified rather than the directory holding them.
    foreach ($program in $programs) {
        Invoke-Rcodesign -Quiet -Arguments @('verify', (Join-Path $app "Contents/MacOS/$($program.Bin)"))
    }
    foreach ($name in $board) {
        Invoke-Rcodesign -Quiet -Arguments @('verify', (Join-Path $app "Contents/MacOS/$name"))
    }
    Invoke-Rcodesign -Quiet -Arguments @('verify', (Join-Path $app 'Contents/Frameworks/libonnxruntime.dylib'))
}

function Set-ZipUnixModes {
    <#
    .SYNOPSIS
        Writes a Unix mode onto every entry of a zip, so the bundle still has
        its executable bit when somebody unpacks it on a Mac.

    .DESCRIPTION
        **A zip written on Windows carries no Unix permissions at all.** .NET
        records the host system as MS-DOS and leaves the external attributes
        zero, and `unzip` on macOS reads the mode only when the host byte says
        Unix - so `Contents/MacOS/unluminous` arrives without its executable bit
        and the application does not start. `ditto -c -k` is what avoids that on
        a Mac; this is what avoids it here.

        The patch is over the central directory, whose layout is fixed: each
        record starts `PK`, the high byte of `version made by` at +4 is the
        host system, and the external attributes at +38 hold the mode in their
        top sixteen bits.

        **The records are found by walking the central directory, never by
        searching the file for their signature** (`task-2517`). The search read
        every `PK 01 02` in the archive, and compressed data holds those four
        bytes by chance: in 1.26.1 the compressed `unluminous` held them, the
        patch wrote into the program's data, its CRC no longer matched, and
        Apple refused the notarisation with "The signature does not include a
        secure timestamp" and "The executable does not have the hardened
        runtime enabled", because it could not read the signature at all. The
        end of central directory record, read from the end of the file, says
        where the directory starts and how many records it holds, and each
        record says how long it is.

    .PARAMETER Path
        The zip to patch.

    .PARAMETER ExecutablePrefix
        Entries under this path get 0755; everything else gets 0644.
    #>
    param([string] $Path, [string] $ExecutablePrefix)

    $bytes = [System.IO.File]::ReadAllBytes($Path)
    # The end of central directory record is the last 22 bytes, unless a comment follows it, so it is
    # looked for backwards from there and must end exactly where its comment says. A comment is at most
    # 65,535 bytes.
    $end = -1
    for ($at = $bytes.Length - 22; $at -ge [Math]::Max(0, $bytes.Length - 22 - 65535); $at--) {
        if ($bytes[$at] -eq 0x50 -and $bytes[$at + 1] -eq 0x4B -and $bytes[$at + 2] -eq 0x05 -and $bytes[$at + 3] -eq 0x06 `
                -and ($at + 22 + [BitConverter]::ToUInt16($bytes, $at + 20)) -eq $bytes.Length) {
            $end = $at
            break
        }
    }
    if ($end -lt 0) { throw "$Path has no end of central directory record" }
    $count = [BitConverter]::ToUInt16($bytes, $end + 10)
    $start = [BitConverter]::ToUInt32($bytes, $end + 16)
    if ($count -eq 0xFFFF -or $start -eq 0xFFFFFFFF) { throw "$Path is a Zip64 archive, which this patch does not read" }
    $at = [int64] $start
    for ($record = 0; $record -lt $count; $record++) {
        if ($bytes[$at] -ne 0x50 -or $bytes[$at + 1] -ne 0x4B -or $bytes[$at + 2] -ne 0x01 -or $bytes[$at + 3] -ne 0x02) {
            throw "$Path has no central directory record where record $record should be"
        }
        $nameLength = [BitConverter]::ToUInt16($bytes, $at + 28)
        $name = [System.Text.Encoding]::UTF8.GetString($bytes, $at + 46, $nameLength)
        # 33261 is 0100755 and 33188 is 0100644, written in decimal because
        # PowerShell has no octal literal.
        $mode = if ($name.StartsWith($ExecutablePrefix)) { 33261 } else { 33188 }

        # 3 is Unix in the host-system byte; without it the mode below is ignored.
        $bytes[$at + 5] = 3
        # Multiplied rather than shifted: PowerShell's -shl works on a signed
        # 32-bit integer, and 0100755 shifted sixteen places overflows it.
        [Array]::Copy([BitConverter]::GetBytes([uint32] ([int64] $mode * 65536)), 0, $bytes, $at + 38, 4)
        $at += 46 + $nameLength + [BitConverter]::ToUInt16($bytes, $at + 30) + [BitConverter]::ToUInt16($bytes, $at + 32)
    }
    [System.IO.File]::WriteAllBytes($Path, $bytes)
}

function New-BundleZip {
    <#
    .SYNOPSIS
        Zips the bundle into releases/, and returns the path.

    .DESCRIPTION
        Written with .NET's zip writer rather than Compress-Archive because the
        bundle holds a nested directory whose paths matter, and because the
        notary reads the entries by name.

    .PARAMETER Version
        The version in the file's name.
    #>
    param([string] $Version)
    New-Item -ItemType Directory -Force -Path $releases | Out-Null
    $zip = Join-Path $releases "Unluminous-$Version-macos.zip"
    if (Test-Path -LiteralPath $zip) { Remove-Item -LiteralPath $zip -Force -Confirm:$false }
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    # The bundle itself, with its own name as the top entry. The working area it
    # sits in holds every installer the Windows build ever kept, so zipping the
    # parent directory puts 80 unrelated executables in the archive - which is
    # what the first version of this did.
    [System.IO.Compression.ZipFile]::CreateFromDirectory(
        $app, $zip, [System.IO.Compression.CompressionLevel]::Optimal, $true)
    Set-ZipUnixModes -Path $zip -ExecutablePrefix 'Unluminous.app/Contents/MacOS/'
    return $zip
}

function Get-NotaryKeyFile {
    <#
    .SYNOPSIS
        The App Store Connect key file rcodesign notarises with, built from the
        three values installer/macos/notarize.env already defines.

    .DESCRIPTION
        NOTARY_KEY, NOTARY_KEY_ID and NOTARY_ISSUER are what build.sh reads on
        the Mac. rcodesign wants the same three folded into one JSON file, so it
        is written to the RAM disk for the length of the submission rather than
        kept: it carries the private key.
    #>
    $scratch = if (Test-Path -LiteralPath 'R:\') { 'R:\unluminous-release' } else { Join-Path $env:TEMP 'unluminous-release' }
    New-Item -ItemType Directory -Force -Path $scratch | Out-Null

    # NOTARY_KEY_SEALED is the whole encoded key, sealed. It is preferred over the three values
    # below because the .p8 those name is an ECDSA private key sitting in the clear, and there is no
    # reason for it to be: rcodesign wants the three folded into one file anyway.
    if ($env:NOTARY_KEY_SEALED) {
        if (-not (Test-Path -LiteralPath $env:NOTARY_KEY_SEALED)) { throw "$($env:NOTARY_KEY_SEALED) is not there" }
        $sealedFile = Join-Path $scratch ('notary-' + [guid]::NewGuid().ToString('N') + '.json')
        Set-Content -Path $sealedFile -Value (Unprotect-Secret -Path $env:NOTARY_KEY_SEALED) -NoNewline
        return $sealedFile
    }

    foreach ($needed in 'NOTARY_KEY', 'NOTARY_KEY_ID', 'NOTARY_ISSUER') {
        if (-not (Get-Item "env:$needed" -ErrorAction SilentlyContinue)) {
            throw "$needed is not set, and neither is NOTARY_KEY_SEALED. installer/macos/notarize.env.example says where each comes from."
        }
    }
    if (-not (Test-Path -LiteralPath $env:NOTARY_KEY)) { throw "NOTARY_KEY points at $($env:NOTARY_KEY), which is not there" }

    $file = Join-Path $scratch ('notary-' + [guid]::NewGuid().ToString('N') + '.json')
    Invoke-Rcodesign -Quiet -Arguments @(
        'encode-app-store-connect-api-key', '-o', $file,
        $env:NOTARY_ISSUER, $env:NOTARY_KEY_ID, $env:NOTARY_KEY)
    return $file
}

# ---------------------------------------------------------------------------
# The build itself.
# ---------------------------------------------------------------------------

if (-not (Test-Path -LiteralPath $rcodesign)) { throw 'rcodesign is missing. Run: pwsh tools/cross/fetch-toolchain.ps1' }
if (-not $Version) { $Version = Get-WorkspaceVersion }

# installer/macos/notarize.env holds the identity and the notary credentials on
# a Mac, and the same file is read here. Anything already in the environment
# wins, so a one-off run can still override it.
$envFile = Join-Path $PSScriptRoot 'notarize.env'
if (Test-Path -LiteralPath $envFile) {
    foreach ($line in Get-Content -Path $envFile) {
        if ($line -match '^\s*([A-Z_][A-Z0-9_]*)\s*=\s*(.*?)\s*$') {
            $name = $Matches[1]
            if (Get-Item "env:$name" -ErrorAction SilentlyContinue) { continue }
            Set-Item "env:$name" ($Matches[2].Trim('"').Trim("'"))
        }
    }
}

# Only a build needs the SDK. Assembling, signing and packaging what is already
# built does not, and asking for it there would make -SkipBuild useless on the
# machine the earlier build ran on.
# -Preflight answers one question and stops: can a macOS build run on this machine? It is here,
# after notarize.env has been read and before anything is built, because that is the moment the
# answer is knowable and nothing has changed yet.
if ($Preflight) {
    $problems = @()
    try { $null = Resolve-Sdk } catch { $problems += 'no macOS SDK (see -Sdk)' }
    if (-not (Test-Path -LiteralPath $rcodesign)) { $problems += 'rcodesign is missing; run tools/cross/fetch-toolchain.ps1' }
    $haveKey = $env:CODESIGN_KEY_SEALED -and $env:CODESIGN_CERT -and
        (Test-Path -LiteralPath $env:CODESIGN_KEY_SEALED) -and (Test-Path -LiteralPath $env:CODESIGN_CERT)
    $haveP12 = $env:CODESIGN_P12 -and (Test-Path -LiteralPath $env:CODESIGN_P12)
    if (-not $haveKey -and -not $haveP12) {
        $problems += 'no Developer ID identity: set CODESIGN_KEY_SEALED with CODESIGN_CERT, or CODESIGN_P12'
    }
    $haveNotary = ($env:NOTARY_KEY_SEALED -and (Test-Path -LiteralPath $env:NOTARY_KEY_SEALED)) -or
        ($env:NOTARY_KEY -and $env:NOTARY_KEY_ID -and $env:NOTARY_ISSUER)
    if (-not $haveNotary) { $problems += 'no notary credential: set NOTARY_KEY_SEALED, or the NOTARY_KEY trio' }

    if ($problems.Count -gt 0) {
        Write-Host ($problems -join '; ')
        exit 1
    }
    Write-Host "ready: SDK, Developer ID identity and notary credential are all present"
    exit 0
}

$sdkRoot = if ($CliOnly -or $SkipBuild) { '' } else { Resolve-Sdk }
Write-Host "Unluminous $Version - macOS, built on Windows"
if ($sdkRoot) { Write-Host "  SDK: $sdkRoot" }

if (-not $SkipBuild) {
    Build-AppleTargets -Targets $appleTargets -SdkRoot $sdkRoot
}
if (-not $CliOnly) {
    if (-not $boardRepo) {
        Write-Warning 'The Tasks board was not built: no agent-tasks-service checkout was found beside this repository. The bundle is built without it.'
    } elseif (-not $SkipBuild) {
        Build-BoardForApple
        $boardBuilt = $true
    } else {
        # With -SkipBuild the board is shipped when an earlier run left both architectures of both programs.
        $boardBuilt = -not ($appleTargets | Where-Object { $t = $_; $boardPrograms | Where-Object { -not (Test-Path -LiteralPath (Join-Path (Get-AppleBoardTargetDir $t) "$t/release/$_")) } })
    }
}

# `task-2306`. The speech model and the universal ONNX Runtime library the bundle ships, fetched once a
# machine and checked against the hashes in `unluminous_voice::install`. The example runs on this machine,
# so it is built for Windows whatever the bundle is for.
$voiceDir = Join-Path $env:LOCALAPPDATA 'Unluminous/package/voice-macos'
if (-not $CliOnly) {
    Write-Host '==> the speech model'
    # A `CC` naming cl.exe with no `INCLUDE` beside it breaks the example's one C dependency (`stacker`),
    # which installer/windows/build.ps1 explains, so it is put aside for this one command.
    $keptCc = $env:CC; $keptCxx = $env:CXX
    if ($env:CC -and -not $env:INCLUDE) { $env:CC = $null; $env:CXX = $null }
    try {
        & cargo run --release --quiet --manifest-path (Join-Path $repo 'Cargo.toml') -p unluminous-voice --example voice -- package $voiceDir macos
        if ($LASTEXITCODE -ne 0) { throw 'packaging the speech model failed' }
    } finally {
        $env:CC = $keptCc
        $env:CXX = $keptCxx
    }
}

if ($CliOnly) {
    Write-Host ''
    Write-Host 'unluminous-cli built for both Apple architectures. The bundle needs the SDK; see -Sdk.'
    return
}

Write-Host '==> Unluminous.app'
New-AppBundle -Version $Version | Out-Null
Write-Host "  $app"

$session = $null
try {
    $session = New-SigningSession
    Write-Host "==> signing ($($session.Kind))"
    Invoke-BundleSigning -Session $session
} finally {
    Remove-SigningSession -Session $session
}

Write-Host '==> zip'
$zip = New-BundleZip -Version $Version
Write-Host "  $zip"

if ($Notarize) {
    if ($SelfSigned) { throw 'a self-signed certificate cannot be notarised' }
    $keyFile = Get-NotaryKeyFile
    try {
        Write-Host '==> notarising; Apple usually answers in two to fifteen minutes'
        # An hour rather than rcodesign's own ten minutes. `task-2198` had two submissions in a row still
        # `InProgress` at Apple after 600 seconds, and the release failed both times with nothing wrong with the
        # bundle. Waiting longer costs nothing when Apple is quick.
        Invoke-Rcodesign -Arguments @(
            'notary-submit', '--api-key-file', $keyFile, '--wait', '--max-wait-seconds', '3600', $zip
        )
        # The ticket is stapled to the application rather than to the zip,
        # because what a person ends up running is the application they dragged
        # out of it, and a stapled ticket is checked with no network.
        Invoke-Rcodesign -Arguments @('staple', $app)
        Write-Host '==> re-zipping, so the delivered archive holds the stapled bundle'
        $zip = New-BundleZip -Version $Version
    } finally {
        if (Test-Path -LiteralPath $keyFile) { Remove-Item -LiteralPath $keyFile -Force -Confirm:$false }
    }
}

Write-Host ''
Write-Host 'checked here:'
Write-Host '  both architectures in both programs'
Write-Host '  the nested unluminous-cli signed, then the bundle signed round it'
Write-Host '  _CodeSignature/CodeResources written, hardened runtime on all four signatures'
Write-Host '  the speech model in Resources, and ONNX Runtime in Frameworks signed and verified'
if ($Notarize) {
    Write-Host '  Apple notarised the archive, and the bundle carries a stapled ticket'
} else {
    Write-Host '  NOT notarised, so Gatekeeper will warn about it'
}
Write-Host ''
Write-Host 'not checked here, because a Mach-O only runs on macOS:'
Write-Host '  that the application starts, that spctl accepts it, and that it behaves under the'
Write-Host '  hardened runtime. installer/macos/build.sh runs spctl on a Mac.'
if ($SelfSigned) {
    Write-Host ''
    Write-Warning 'signed with a throwaway certificate. Gatekeeper rejects these; this proves the pipeline, not a release.'
}
