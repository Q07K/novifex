# Installs the built .exe silently, checks that the app opens and loads its page, then removes it.
# Once the app in the page runs, it puts the open tab before the name: "New chat - Novifex". So the title proves that the
# page loaded. The bare "Novifex" of the page is gone too soon to wait for.
# Meant for throwaway CI machines.
$ErrorActionPreference = 'Stop'

$bundle = 'src-tauri/target/release/bundle/nsis'
$installer = @(Get-ChildItem $bundle -Filter '*.exe' -File)
if ($installer.Count -ne 1) { throw "Expected one installer in $bundle, found $($installer.Count)." }

$target = Join-Path ([IO.Path]::GetTempPath()) 'novifex-smoke'
if (Test-Path $target) { throw "$target already exists. Remove it first." }

$setup = Start-Process $installer[0].FullName -ArgumentList '/S', "/D=$target" -Wait -PassThru
if ($setup.ExitCode -ne 0) { throw "Installer exited with $($setup.ExitCode)." }

$app = Start-Process (Join-Path $target 'novifex-desktop.exe') -PassThru
try {
  $deadline = (Get-Date).AddSeconds(30)
  do {
    Start-Sleep -Milliseconds 500
    $app.Refresh()
    if ($app.HasExited) { throw "The app exited early with $($app.ExitCode)." }
  } until ($app.MainWindowTitle -like '* - Novifex' -or (Get-Date) -gt $deadline)
  if ($app.MainWindowTitle -notlike '* - Novifex') { throw "The page did not load within 30 seconds. Window title: '$($app.MainWindowTitle)'" }
  Write-Host 'Page loaded.'

  # Give the page a moment to paint, then keep a picture for reviewers.
  Start-Sleep -Seconds 2
  Add-Type -AssemblyName System.Windows.Forms, System.Drawing
  $screen = [Windows.Forms.Screen]::PrimaryScreen.Bounds
  $picture = [Drawing.Bitmap]::new($screen.Width, $screen.Height)
  [Drawing.Graphics]::FromImage($picture).CopyFromScreen($screen.Location, [Drawing.Point]::Empty, $screen.Size)
  $picture.Save("$PWD/src-tauri/target/screenshot.png")
} finally {
  if (-not $app.HasExited) { $app.Kill($true); $app.WaitForExit() }
}

$uninstaller = @(Get-ChildItem $target -Filter 'Uninstall*.exe')
if ($uninstaller.Count -ne 1) { throw 'Uninstaller is missing.' }
Start-Process $uninstaller[0].FullName -ArgumentList '/S', "_?=$target" -Wait
foreach ($name in 'novifex.exe', 'novifex-desktop.exe') {
  if (Test-Path (Join-Path $target $name)) { throw "$name is still there after uninstalling." }
}
Write-Host 'Install, open and uninstall all worked.'
