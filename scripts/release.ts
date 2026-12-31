// Prépare, signe et publie les installateurs. Les clés restent sur cet ordinateur.
//   bun scripts/release.ts fetch                      (prend les fichiers compilés par GitHub, puis les signe)
//   bun scripts/release.ts build [exe] [apk] [deb]    (compile ici à la place)
//   bun scripts/release.ts publish "Ce qui change"
import { $ } from 'bun'
import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync, copyFileSync } from 'node:fs'
import { join } from 'node:path'

process.chdir(join(import.meta.dir, '..'))
const REPO = 'like2300/camu-cartes'
const { version } = await Bun.file('package.json').json()
const secret = (f: string) => readFileSync('.secrets/' + f, 'utf8').trim()
const key = () => ({ TAURI_SIGNING_PRIVATE_KEY: secret('updater.key'), TAURI_SIGNING_PRIVATE_KEY_PASSWORD: secret('updater.pass') })
const out = (os: string, ext: string) => `release/CAMU-Cartes_${version}_${os}.${ext}`
const FILES = { exe: out('windows', 'exe'), apk: out('android', 'apk'), deb: out('linux', 'deb') }

function take(dir: string, ext: string, to: string) {
  const f = readdirSync(dir).find((f) => f.endsWith(ext) && (ext === '.apk' || f.includes(version)))
  if (!f) throw new Error(`Aucun fichier ${ext} dans ${dir}`)
  copyFileSync(join(dir, f), to)
  if (existsSync(join(dir, f + '.sig'))) copyFileSync(join(dir, f + '.sig'), to + '.sig')
}

async function build(which: string[]) {
  mkdirSync('release', { recursive: true })
  const env = { ...process.env, ...key() }
  const want = (k: string) => !which.length || which.includes(k)
  if (want('exe')) {
    await $`bunx tauri build --target x86_64-pc-windows-gnu --bundles nsis`.env(env)
    take('target/x86_64-pc-windows-gnu/release/bundle/nsis', '.exe', FILES.exe)
  }
  if (want('deb')) {
    await $`bunx tauri build --bundles deb`.env(env)
    take('target/release/bundle/deb', '.deb', FILES.deb)
  }
  if (want('apk')) {
    await $`bunx tauri android build --apk --target aarch64 armv7`.env(env)
    take('src-tauri/gen/android/app/build/outputs/apk/universal/release', '.apk', FILES.apk)
    await $`bunx tauri signer sign ${FILES.apk}`.env(env).quiet()
  }
}

/** Récupère la dernière compilation réussie de GitHub Actions et la signe avec les clés locales. */
async function fetchBuilt() {
  const run = (await $`gh run list --repo ${REPO} --workflow build.yml --branch main --status success --limit 1 --json databaseId -q .[0].databaseId`.text()).trim()
  if (!run) throw new Error('Aucune compilation réussie sur GitHub.')
  await $`rm -rf release && mkdir -p release/brut`
  for (const n of ['windows', 'linux', 'android']) await $`gh run download ${run} --repo ${REPO} -n ${n} -D release/brut/${n}`
  await sign()
}
async function sign() {
  take('release/brut/windows', '.exe', FILES.exe)
  take('release/brut/linux', '.deb', FILES.deb)
  const raw = 'release/brut/android/' + readdirSync('release/brut/android').find((f) => f.endsWith('.apk'))
  const sdk = join(process.env.ANDROID_HOME!, 'build-tools')
  const tools = join(sdk, readdirSync(sdk).sort().at(-1)!)
  await $`${tools}/zipalign -P 16 -f 4 ${raw} release/brut/aligned.apk`
  await $`${tools}/apksigner sign --ks .secrets/android.jks --ks-key-alias camu-cartes --ks-pass file:.secrets/android.pass --out ${FILES.apk} release/brut/aligned.apk`
  await $`rm -f ${FILES.apk}.idsig`
  for (const f of Object.values(FILES)) await $`bunx tauri signer sign ${f}`.env({ ...process.env, ...key() }).quiet()
}

async function publish(notes: string) {
  const at = (f: string) => ({ signature: readFileSync(f + '.sig', 'utf8').trim(), url: `https://github.com/${REPO}/releases/download/v${version}/${f.split('/').pop()}` })
  const platforms = { 'windows-x86_64': at(FILES.exe), 'linux-x86_64': at(FILES.deb), android: at(FILES.apk) }
  writeFileSync('release/latest.json', JSON.stringify({ version, notes, pub_date: new Date().toISOString(), platforms }, null, 2))
  await $`gh release create v${version} ${Object.values(FILES)} release/latest.json --repo ${REPO} --title ${'CAMU Cartes ' + version} --notes ${notes}`
}

const [cmd, ...args] = process.argv.slice(2)
if (cmd === 'build') await build(args)
else if (cmd === 'fetch') await fetchBuilt()
else if (cmd === 'sign') await sign()
else if (cmd === 'publish' && args[0]) await publish(args[0])
else console.log('Usage : bun scripts/release.ts fetch | sign | build [exe] [apk] [deb] | publish "Ce qui change"')
