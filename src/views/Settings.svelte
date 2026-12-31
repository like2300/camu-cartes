<script lang="ts">
  import qrcode from 'qrcode-generator'
  import { call, pick, plural, save, SHEETS, ST } from '../lib/api'
  import { act, admin, app, can, lock, PAGES, refresh, syncNow, toast } from '../lib/state.svelte'
  import { checkUpdate, theme, setTheme, delay, setDelay } from '../lib/system.svelte'
  import Icon from '../lib/Icon.svelte'
  import Sheet from '../lib/Sheet.svelte'
  import PinPad from '../lib/PinPad.svelte'
  import Join from '../lib/Join.svelte'

  const y = $derived(app.st!.sync)
  const when = (t: number) => new Date(t).toLocaleString('fr-FR', { day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit' })
  let busy = $state('')
  async function go(id: string, f: () => Promise<unknown>) { busy = id; try { await f() } catch (e) { toast(e, true) } busy = '' }

  // --- synchronisation ---
  let ask = $state<'' | 'on' | 'off' | 'join' | 'wipe' | 'restore' | 'pin' | 'users'>('')
  let pair = $state<{ code: string; svg: string } | null>(null)
  const enable = () => go('on', async () => { app.st = await call('sync_enable'); ask = ''; toast('Synchronisation activée') })
  const newCode = () => go('pair', async () => {
    const r = await call('pair_code')
    const q = qrcode(0, 'M')
    q.addData(r.qr)
    q.make()
    pair = { code: r.code, svg: q.createSvgTag({ cellSize: 7, margin: 2, scalable: true }) }
  })
  const endPair = () => { pair = null; refresh() }

  // --- données ---
  const out = (c: string) => go(c, async () => { if (await save(await call(c))) toast('Fichier enregistré') })
  const refs = () => go('refs', async () => { const f = await pick(SHEETS); if (f) await act('import_refs', { ...f }, (r) => plural(r.added, 'ligne ajoutée', 'lignes ajoutées')) })
  const restore = () => go('restore', async () => { const f = await pick('.json,application/json'); if (f && (await act('restore', { b64: f.b64 }, (r) => plural(r.records, 'assuré restauré', 'assurés restaurés')))) ask = '' })
  let merge = $state<any>(null), choices = $state<Record<string, string>>({})
  const openMerge = () => go('merge', async () => {
    const f = await pick('.json,application/json')
    if (!f) return
    merge = await call('merge_preview', { ...f })
    choices = Object.fromEntries(merge.conflicts.map((c: any) => [c.id, 'recent']))
  })
  let word = $state('')

  // --- comptes ---
  let users = $state<any[]>([]), edit = $state<any>(null), drop = $state<any>(null)
  const loadUsers = async () => (users = await call('users'))
  const openUsers = () => { loadUsers(); ask = 'users' }
  const saveUser = async () => { if (await act('user_save', $state.snapshot(edit), 'Compte enregistré')) { edit = null; loadUsers() } }

  // --- code PIN ---
  let step = $state(0), pins: string[] = [], err = $state('')
  async function pin(p: string) {
    err = ''
    pins[step] = p
    if (step < 2) return void step++
    if (pins[1] !== pins[2]) { step = 1; err = 'Les deux codes sont différents.'; return }
    try { await call('pin_change', { old: pins[0], pin: pins[1] }); toast('Code PIN changé'); ask = ''; syncNow() } catch (e) { step = String(e).includes('ancien') ? 0 : 1; err = String(e) }
  }
</script>

{#snippet row(icon: string, title: string, desc: string, btn: string, fn: () => void, id = '', cls = '')}
  <div class="row"><Icon name={icon} /><span><b>{title}</b><span class="sub">{desc}</span></span><button class="btn {cls}" onclick={fn} disabled={!!busy}>{busy && busy === id ? 'Patientez…' : btn}</button></div>
{/snippet}

<h2>Synchronisation</h2>
<div class="card">
  {#if y.on}
    <div class="row"><i class="st {y.error ? 'red' : 'green'}" class:spin={y.busy}><Icon name={y.error ? 'warn' : 'sync'} /></i><span><b>{y.error ? 'Synchronisation en pause' : 'Synchronisation active'}</b><span class="sub">{y.error ?? (y.at ? `Dernière fois : ${when(y.at)}` : 'En cours')}{#if y.pending}{' · '}{plural(y.pending, 'changement')} à envoyer{/if}</span></span><button class="btn" onclick={() => go('sync', syncNow)} disabled={!!busy}>Synchroniser</button></div>
    {#if admin()}
      {@render row('phone', 'Connecter un appareil', 'Affiche un QR code et un code à taper.', 'Afficher le code', newCode, 'pair', 'pri')}
      {@render row('x', 'Déconnecter cet appareil', 'Les données restent ici, mais ne sont plus partagées.', 'Déconnecter', () => (ask = 'off'))}
    {/if}
  {:else if admin()}
    {@render row('sync', 'Partager entre appareils', 'Ordinateur et téléphone, avec les mêmes données chiffrées.', 'Activer', () => (ask = 'on'), 'on', 'pri')}
    {@render row('qr', 'Rejoindre un autre espace', 'Ajoute les données de cet appareil à un espace existant.', 'Rejoindre', () => (ask = 'join'))}
  {:else}<div class="row"><Icon name="sync" /><span><b>Synchronisation arrêtée</b><span class="sub">L'administrateur peut l'activer.</span></span></div>{/if}
</div>

<h2>Sécurité</h2>
<div class="card">
  {@render row('lock', 'Code PIN', `Compte : ${app.st!.me?.name}`, 'Changer', () => { step = 0; err = ''; ask = 'pin' })}
  <div class="row"><Icon name="clock" /><span><b>Verrouillage automatique</b><span class="sub">Quand personne ne touche à l'app.</span></span><select class="in" value={String(delay.min)} onchange={(e) => setDelay(+e.currentTarget.value)} aria-label="Délai"><option value="2">2 minutes</option><option value="5">5 minutes</option><option value="15">15 minutes</option><option value="60">1 heure</option></select></div>
  {#if admin()}{@render row('people', 'Utilisateurs', `${plural(app.st!.users.length, 'compte')}, avec leurs accès`, 'Gérer', openUsers)}{/if}
  {@render row('left', 'Fermer la session', 'Le code PIN sera demandé.', 'Verrouiller', lock)}
</div>

{#if admin() || can('base')}
  <h2>Données</h2>
  <div class="card">
    {#if can('base')}
      {@render row('people', 'Base de référence', 'Les cartes déjà produites, pour trouver les doublons.', 'Importer', refs, 'refs')}
      {@render row('down', 'Exporter vers Excel', 'Toutes les données, une feuille par sujet.', 'Exporter', () => out('export_all'), 'export_all')}
    {/if}
    {#if admin()}
      {@render row('shield', 'Sauvegarder', 'Un fichier .json complet. Il contient les données des assurés.', 'Sauvegarder', () => out('backup'), 'backup')}
      {@render row('up', 'Restaurer', "Les sauvegardes de l'ancien programme marchent aussi.", 'Restaurer', () => (ask = 'restore'))}
      {@render row('merge', 'Fusionner un autre poste', "Ajoute la sauvegarde d'un autre ordinateur.", 'Fusionner', openMerge, 'merge')}
      {@render row('trash', 'Tout effacer', 'Supprime toutes les données de gestion.', 'Effacer', () => { word = ''; ask = 'wipe' })}
    {/if}
  </div>
{/if}

<h2>Application</h2>
<div class="card">
  <div class="row"><Icon name="gear" /><span><b>Apparence</b></span><select class="in" value={theme.pick} onchange={(e) => setTheme(e.currentTarget.value)} aria-label="Apparence"><option value="auto">Comme le système</option><option value="light">Claire</option><option value="dark">Sombre</option></select></div>
  {@render row('doc', "Guide d'utilisation", 'Un document Word à imprimer ou partager.', 'Télécharger', () => out('export_guide'), 'export_guide')}
  {@render row('down', 'Mises à jour', `Version ${app.info.version}`, 'Rechercher', () => go('upd', () => checkUpdate(true)), 'upd')}
</div>

{#if ask === 'on'}
  <Sheet title="Activer la synchronisation" onclose={() => (ask = '')}>
    <p>Les données de cet appareil seront envoyées sur Internet, <b>chiffrées avant de partir</b>. Seuls les appareils que vous connectez peuvent les lire.</p>
    <p class="sub" style="margin-top:10px">Gardez toujours une sauvegarde : si vous perdez tous vos appareils, personne ne pourra déchiffrer les données.</p>
    {#snippet actions()}<button class="btn" onclick={() => (ask = '')}>Annuler</button><button class="btn pri" onclick={enable} disabled={!!busy}>{busy ? 'Envoi…' : 'Activer'}</button>{/snippet}
  </Sheet>
{:else if ask === 'off'}
  <Sheet title="Déconnecter cet appareil ?" onclose={() => (ask = '')}>
    <p>Cet appareil garde ses données, mais ne recevra plus les changements des autres. Pour revenir, il faudra un nouveau code.</p>
    {#snippet actions()}<button class="btn" onclick={() => (ask = '')}>Annuler</button><button class="btn bad" onclick={async () => { await act('sync_disable', {}, 'Appareil déconnecté'); ask = '' }}>Déconnecter</button>{/snippet}
  </Sheet>
{:else if ask === 'join'}
  <Sheet title="Synchronisation" onclose={() => (ask = '')}><Join ondone={() => (ask = '')} /></Sheet>
{:else if ask === 'pin'}
  <Sheet title={['Votre code actuel', 'Nouveau code PIN', 'Encore une fois'][step]} onclose={() => (ask = '')}>{#key step}<PinPad onpin={pin} error={err} />{/key}</Sheet>
{:else if ask === 'restore'}
  <Sheet title="Restaurer une sauvegarde" onclose={() => (ask = '')}>
    <div class="note amber"><Icon name="warn" /><span>Toutes les données actuelles seront remplacées{y.on ? ', sur tous les appareils connectés' : ''}. Faites d'abord une sauvegarde.</span></div>
    {#snippet actions()}<button class="btn" onclick={() => out('backup')}>Sauvegarder d'abord</button><button class="btn bad" onclick={restore} disabled={!!busy}>Choisir le fichier</button>{/snippet}
  </Sheet>
{:else if ask === 'wipe'}
  <Sheet title="Tout effacer" onclose={() => (ask = '')}>
    <div class="note red"><Icon name="warn" /><span>Assurés, livraisons, stock et historique seront supprimés{y.on ? ' sur tous les appareils connectés' : ''}. Les comptes restent. Cette action est définitive.</span></div>
    <label class="field"><span>Tapez EFFACER pour confirmer</span><input class="in" bind:value={word} autocomplete="off" autocapitalize="characters" /></label>
    {#snippet actions()}<button class="btn" onclick={() => (ask = '')}>Annuler</button><button class="btn bad" disabled={word !== 'EFFACER'} onclick={async () => { await act('wipe', { confirm: word }, 'Données effacées'); ask = '' }}>Tout effacer</button>{/snippet}
  </Sheet>
{:else if ask === 'users' && !edit && !drop}
  <Sheet title="Utilisateurs" onclose={() => (ask = '')}>
    <div class="ul">
      {#each users as u (u.id)}
        <div><span><b>{u.name}</b><span class="sub">{u.role === 'admin' ? 'Administrateur' : u.perms.map((p: string) => PAGES.find((x) => x.id === p)?.name).join(', ')}</span></span>
          <button class="icon" aria-label="Modifier {u.name}" onclick={() => (edit = { ...u, perms: [...u.perms], pin: '' })}><Icon name="edit" size={18} /></button>
          {#if u.id !== app.st!.me?.id}<button class="icon" aria-label="Supprimer {u.name}" onclick={() => (drop = u)}><Icon name="trash" size={18} /></button>{/if}</div>
      {/each}
    </div>
    {#snippet actions()}<button class="btn pri" onclick={() => (edit = { name: '', role: 'user', perms: PAGES.map((p) => p.id), pin: '' })}><Icon name="plus" size={16} />Ajouter un utilisateur</button>{/snippet}
  </Sheet>
{/if}
{#if edit}
  <Sheet title={edit.id ? 'Modifier le compte' : 'Nouvel utilisateur'} onclose={() => (edit = null)}>
    <label class="field"><span>Nom</span><input class="in" bind:value={edit.name} maxlength="60" /></label>
    <div class="two">
      <label class="field"><span>Rôle</span><select class="in" bind:value={edit.role}><option value="user">Utilisateur</option><option value="admin">Administrateur</option></select></label>
      <label class="field"><span>{edit.id ? 'Nouveau code PIN' : 'Code PIN (6 chiffres)'}</span><input class="in" type="password" inputmode="numeric" maxlength="6" autocomplete="new-password" placeholder={edit.id ? 'Inchangé' : ''} bind:value={edit.pin} /></label>
    </div>
    {#if edit.role === 'user'}<div class="field"><span>Pages autorisées</span><div class="perms">{#each PAGES as p (p.id)}<label><input type="checkbox" value={p.id} bind:group={edit.perms} />{p.name}</label>{/each}</div></div>{/if}
    {#snippet actions()}<button class="btn" onclick={() => (edit = null)}>Annuler</button><button class="btn pri" onclick={saveUser} disabled={!edit?.name.trim() || (!edit.id && edit.pin.length !== 6)}>Enregistrer</button>{/snippet}
  </Sheet>
{/if}
{#if drop}
  <Sheet title="Supprimer ce compte ?" onclose={() => (drop = null)}>
    <p><b>{drop.name}</b> ne pourra plus ouvrir l'application. Son travail reste enregistré.</p>
    {#snippet actions()}<button class="btn" onclick={() => (drop = null)}>Annuler</button><button class="btn bad" onclick={async () => { await act('user_delete', { id: drop.id }, 'Compte supprimé'); drop = null; loadUsers() }}>Supprimer</button>{/snippet}
  </Sheet>
{/if}
{#if pair}
  <Sheet title="Connecter un appareil" onclose={endPair}>
    <ol><li>Installez CAMU Cartes sur l'autre appareil.</li><li>Choisissez « Rejoindre un espace ».</li><li>Scannez ce QR code, ou tapez le code.</li></ol>
    <div class="qr">{@html pair.svg}</div>
    <p class="code sel">{pair.code}</p>
    <p class="sub c">Le code marche une seule fois, pendant 10 minutes. Ne l'envoyez à personne.</p>
    {#snippet actions()}<button class="btn" onclick={newCode} disabled={!!busy}>Nouveau code</button><button class="btn pri" onclick={endPair}>Terminé</button>{/snippet}
  </Sheet>
{/if}
{#if merge}
  <Sheet title="Fusionner deux postes" onclose={() => (merge = null)} wide>
    <div class="cmp">
      <div class="card"><b>Cet appareil</b><span class="sub">{plural(merge.here.records, 'assuré')} · {plural(merge.here.deliveries, 'livraison')}</span></div>
      <div class="card"><b>Autre poste</b><span class="sub">{plural(merge.there.records, 'assuré')} · {plural(merge.there.deliveries, 'livraison')}</span></div>
    </div>
    <p>{plural(merge.fresh, 'nouvel assuré', 'nouveaux assurés')} à ajouter. {merge.conflicts.length ? `${plural(merge.conflicts.length, 'assuré')} avec un statut différent :` : 'Aucun conflit.'}</p>
    {#if merge.conflicts.length}
      <div class="ul">{#each merge.conflicts as c (c.id)}<div><span><b>{c.nom}</b><span class="sub">{c.nc} · {c.co}</span></span><select class="in" bind:value={choices[c.id]} aria-label="Version à garder pour {c.nom}"><option value="recent">La plus avancée</option><option value="here">Ici : {ST[c.here]?.[0]}</option><option value="there">Autre : {ST[c.there]?.[0]}</option></select></div>{/each}</div>
    {/if}
    {#snippet actions()}<button class="btn" onclick={() => (merge = null)}>Annuler</button><button class="btn pri" onclick={async () => { if (await act('merge_apply', { choices: $state.snapshot(choices) }, 'Fusion terminée')) merge = null }}>Fusionner</button>{/snippet}
  </Sheet>
{/if}

<style>
  h2 { font-size: 15px; margin: 26px 0 8px } h2:first-child { margin-top: 0 }
  .row { display: flex; align-items: center; gap: 16px; padding: 13px 16px; border-bottom: 1px solid var(--line); min-height: 62px } .row:last-child { border: 0 }
  .row > :global(svg) { flex: none; color: var(--sub) }
  .row > span { flex: 1; display: grid; min-width: 0 } .row b { font-weight: 500 } .row .sub { font-size: 13px }
  .row .in { width: auto } .row .btn { flex: none }
  .st { color: var(--c); display: grid; flex: none }
  ol { padding-left: 20px; line-height: 1.8 }
  .qr { width: 232px; margin: 16px auto 8px; background: #fff; border-radius: 14px; padding: 8px } .qr :global(svg) { display: block; width: 100%; height: auto }
  .code { text-align: center; font: 600 28px ui-monospace, Consolas, monospace; letter-spacing: .08em } .c { text-align: center }
  .ul > div { display: flex; align-items: center; gap: 8px; padding: 10px 0; border-bottom: 1px solid var(--line) } .ul > div:last-child { border: 0 } .ul span:has(> b) { flex: 1; display: grid; min-width: 0 } .ul .sub { font-size: 13px } .ul .in { width: auto }
  .perms { display: grid; grid-template-columns: 1fr 1fr; gap: 10px; padding-top: 4px } .perms label { display: flex; align-items: center; gap: 10px }
  .cmp { display: grid; grid-template-columns: 1fr 1fr; gap: 10px; margin-bottom: 14px } .cmp .card { padding: 14px; display: grid }
  @media (max-width: 760px) { .row { gap: 12px; padding: 12px 14px } .row .btn { min-height: 40px; padding: 5px 12px; font-size: 14px } .row .in { min-height: 40px; font-size: 14px; max-width: 150px } .row > :global(svg) { display: none } }
</style>
