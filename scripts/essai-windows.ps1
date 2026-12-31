# Installe l'app comme une personne le ferait, l'ouvre, puis fait le parcours principal.
$ErrorActionPreference = 'Stop'
New-Item -ItemType Directory -Force essai | Out-Null
try { Set-DisplayResolution -Width 1600 -Height 1000 -Force } catch { Write-Host "Résolution inchangée" }
$setup = Get-ChildItem target/release/bundle/nsis/*.exe | Select-Object -First 1
Start-Process $setup.FullName -ArgumentList '/S' -Wait
$exe = Get-ChildItem "$env:LOCALAPPDATA\CAMU Cartes\*.exe" | Where-Object Name -notmatch 'uninstall' | Select-Object -First 1
Write-Host "Installé : $($exe.FullName)"
$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = '--remote-debugging-port=9222 --remote-allow-origins=*'
# WebView2 lit aussi ce réglage, prévu pour les tests.
New-Item -Force 'HKCU:\Software\Policies\Microsoft\Edge\WebView2\AdditionalBrowserArguments' | Out-Null
Set-ItemProperty 'HKCU:\Software\Policies\Microsoft\Edge\WebView2\AdditionalBrowserArguments' $exe.Name $env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS
$app = Start-Process $exe.FullName -PassThru
Start-Sleep 8
if ($app.HasExited) { throw "L'app s'est fermée (code $($app.ExitCode))" }
bun add --no-save puppeteer-core
bun scripts/essai-windows.mjs
$code = $LASTEXITCODE
Stop-Process -Id $app.Id
exit $code
