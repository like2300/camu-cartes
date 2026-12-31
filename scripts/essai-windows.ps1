# Installe l'app comme une personne le ferait et photographie son ouverture. Puis
# lance une copie pilotable (essai.conf.json) pour faire le parcours principal.
$ErrorActionPreference = 'Stop'
New-Item -ItemType Directory -Force essai | Out-Null
$setup = Get-ChildItem target/release/bundle/nsis/*.exe | Select-Object -First 1
Start-Process $setup.FullName -ArgumentList '/S' -Wait
$exe = Get-ChildItem "$env:LOCALAPPDATA\CAMU Cartes\*.exe" | Where-Object Name -notmatch 'uninstall' | Select-Object -First 1
$app = Start-Process $exe.FullName -PassThru
Start-Sleep 8
if ($app.HasExited) { throw "L'app s'est fermée (code $($app.ExitCode))" }
bun add --no-save puppeteer-core
bun scripts/essai-windows.mjs ouverture
Stop-Process -Id $app.Id
Start-Sleep 2
bun run tauri build --no-bundle --config src-tauri/essai.conf.json
$app = Start-Process target/release/camu-cartes.exe -PassThru
bun scripts/essai-windows.mjs
$code = $LASTEXITCODE
Stop-Process -Id $app.Id -ErrorAction SilentlyContinue
exit $code
