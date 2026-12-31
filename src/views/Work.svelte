<script lang="ts">
  import { fade } from 'svelte/transition'
  import { call, fd, nn, plural, save, today, type Rec } from '../lib/api'
  import { act, app, can, toast } from '../lib/state.svelte'
  import Records from '../lib/Records.svelte'
  import Sheet from '../lib/Sheet.svelte'
  import Motif from '../lib/Motif.svelte'
  import Icon from '../lib/Icon.svelte'
  import Edit from '../lib/Edit.svelte'

  let { page }: { page: 'base' | 'prod' | 'trans' | 'rej' | 'dup' } = $props()

  const TABS: Record<string, [string, string][]> = {
    base: [['all', 'Assurés'], ['refs', 'Base de référence']],
    prod: [],
    trans: [['ready', 'À envoyer'], ['log', 'Livraisons'], ['sent', 'Cartes transmises']],
    rej: [['mark', 'Signaler un rejet'], ['fix', 'À réimprimer'], ['all', 'Registre']],
    dup: [['todo', 'À décider'], ['all', 'Registre']],
  }
  const first = () => TABS[page][0]?.[0] ?? ''
  let tab = $state(first())
  let query = $state<Record<string, unknown>>({})
  let log = $state<any[]>([])
  let refs = $state<any>({ total: 0, rows: [] }), rq = $state('')
  $effect(() => { app.rev; if (page === 'trans' && tab === 'log') call('deliveries').then((l) => (log = l)).catch((e) => toast(e, true)) })
  $effect(() => { app.rev; if (page === 'base' && tab === 'refs') call('refs', { q: rq }).then((r) => (refs = r)).catch((e) => toast(e, true)) })
  async function moreRefs() { const r = await call('refs', { q: rq, offset: refs.rows.length }); refs = { total: r.total, rows: [...refs.rows, ...r.rows] } }

  // --- actions sur une sélection ---
  type Kind = 'produce' | 'reject' | 'reprint' | 'reprinted' | 'send' | 'yes' | 'no'
  let job = $state<{ kind: Kind; ids: string[]; clear: () => void } | null>(null)
  let date = $state(today()), motif = $state(''), action = $state(''), obs = $state(''), recip = $state(''), busy = $state(false), stock = $state<number | null>(null)
  const J: Record<Kind, { t: string; b: string; cls: string; done: [string, string]; uses?: boolean }> = {
    produce: { t: 'Marquer comme produites', b: 'Confirmer la production', cls: 'pri', done: ['carte produite', 'cartes produites'], uses: true },
    reject: { t: 'Signaler un rejet', b: 'Confirmer le rejet', cls: 'bad', done: ['carte rejetée', 'cartes rejetées'], uses: true },
    reprint: { t: 'Envoyer en réimpression', b: 'Confirmer', cls: 'pri', done: ['carte à réimprimer', 'cartes à réimprimer'] },
    reprinted: { t: 'Cartes réimprimées', b: 'Confirmer la réimpression', cls: 'pri', done: ['carte réimprimée', 'cartes réimprimées'], uses: true },
    send: { t: 'Transmettre les cartes', b: 'Confirmer la livraison', cls: 'pri', done: ['carte transmise', 'cartes transmises'] },
    yes: { t: 'Confirmer les doublons', b: 'Exclure de la production', cls: 'bad', done: ['doublon exclu', 'doublons exclus'] },
    no: { t: "Ce n'est pas un doublon", b: 'Remettre en production', cls: 'pri', done: ['carte remise en production', 'cartes remises en production'] },
  }
  function start(kind: Kind, ids: string[], clear: () => void) {
    date = today(); motif = action = obs = recip = ''; stock = null
    job = { kind, ids, clear }
    if (J[kind].uses && can('stock')) call('stock').then((s) => (stock = s.sru.now)).catch(() => {})
  }
  async function run() {
    if (!job) return
    busy = true
    const { kind, clear } = job
    const ids = $state.snapshot(job.ids)
    const r = await act(kind === 'yes' || kind === 'no' ? 'dup_decide' : kind, { ids, date, motif, action, obs, recip, confirm: kind === 'yes' }, (r) => plural(r.n, ...J[kind].done))
    busy = false
    if (r) { clear(); job = null }
  }
  const D = {
    di: { name: 'Importé le', get: (r: Rec) => (r.di ? fd(r.di) : '') },
    dp: { name: 'Produit le', get: (r: Rec) => (r.dp ? fd(r.dp) : '') },
    dt: { name: 'Transmis le', get: (r: Rec) => (r.dt ? fd(r.dt) : '') },
    dr: { name: 'Rejeté le', get: (r: Rec) => (r.date_rejet ? fd(r.date_rejet) : '') },
    motif: { name: 'Motif', get: (r: Rec) => r.motif },
    act: { name: 'Action', get: (r: Rec) => r.action },
    recip: { name: 'Reçu par', get: (r: Rec) => r.recip },
    src: { name: 'Déjà vu dans', get: (r: Rec) => r.dup_source ?? 'Base ou lot précédent' },
    dm: { name: 'Motif', get: (r: Rec) => r.dup_motif },
    dec: { name: 'Décision', get: (r: Rec) => (r.dup_decision === 'confirme' ? 'Confirmé, exclu' : r.dup_decision === 'infirme' ? 'Infirmé' : 'À décider') },
  }
  let edit = $state<Rec | null>(null)
  let kill = $state<any>(null)
  async function exp() { try { if (await save(await call('export_base', $state.snapshot(query)))) toast('Fichier enregistré') } catch (e) { toast(e, true) } }
</script>

{#if TABS[page].length}
  <div class="tabs" role="tablist">
    {#each TABS[page] as [id, l] (id)}<button role="tab" aria-selected={tab === id} class:on={tab === id} onclick={() => (tab = id)}>{l}</button>{/each}
  </div>
{/if}

{#key tab}
  <div in:fade={{ duration: 160 }}>
    {#if page === 'base' && tab === 'all'}
      <Records view="base" cols={[D.di, D.dp, D.dt]} badge onopen={(r) => (edit = r)} empty={['Aucun assuré', 'Importez un lot pour commencer.']} bind:query
        sts={[['', 'Tous les statuts'], ['en_attente', 'En attente'], ['produit', 'Produit'], ['rejete', 'Rejeté'], ['en_reimp', 'Réimp. en cours'], ['reimprimi', 'Réimprimé'], ['doublon', 'Doublon'], ['transmis', 'Transmis']]}>
        {#snippet extra()}<button class="btn" onclick={exp}><Icon name="down" size={16} />Exporter</button>{/snippet}
      </Records>
    {:else if page === 'base'}
      <p class="sub intro">Les cartes produites avant cette application. Elles servent à trouver les doublons à chaque import.</p>
      <div class="rb"><input class="in" type="search" placeholder="Rechercher" bind:value={rq} aria-label="Rechercher dans la base de référence" /><span class="sub num">{plural(refs.total, 'ligne')}</span></div>
      {#if refs.rows.length}
        <div class="card list">{#each refs.rows as r (r.id)}<div><span><b>{r.nom} {r.prenom}</b><span class="sub">{r.co}</span></span><span class="num">{r.nc}</span></div>{/each}</div>
        {#if refs.rows.length < refs.total}<p class="mid"><button class="btn" onclick={moreRefs}>Afficher la suite</button></p>{/if}
      {:else}<div class="card empty"><Icon name="people" size={34} /><b>{rq ? 'Aucun résultat' : 'Base vide'}</b>{rq ? 'Changez la recherche.' : 'Importez-la depuis Réglages, Données.'}</div>{/if}
    {:else if page === 'prod'}
      <Records view="prod" cols={[D.di]} empty={['Tout est produit', 'Aucune carte en attente.']}>
        {#snippet actions(ids, clear)}<button class="btn pri" onclick={() => start('produce', ids, clear)}><Icon name="check" size={16} />Produites</button>{/snippet}
      </Records>
    {:else if page === 'trans' && tab === 'ready'}
      <Records view="trans" st={['produit', 'reimprimi']} cols={[D.dp]} empty={['Rien à envoyer', 'Les cartes produites arrivent ici.']}>
        {#snippet actions(ids, clear)}<button class="btn pri" onclick={() => start('send', ids, clear)}><Icon name="send" size={16} />Transmettre</button>{/snippet}
      </Records>
    {:else if page === 'trans' && tab === 'sent'}
      <Records view="trans" st={['transmis']} cols={[D.dp, D.dt, D.recip]} empty={['Aucune carte transmise', 'Le détail des livraisons arrive ici.']} />
    {:else if page === 'trans'}
      {#if log.length}
        <div class="card list">{#each log as t (t.id)}<div><strong class="num">{nn(t.nb)}</strong><span><b>{t.co}</b><span class="sub">{[fd(t.date), `reçu par ${t.recip}`, t.obs].filter(Boolean).join(' · ')}</span></span><button class="icon" aria-label="Retirer cette livraison" onclick={() => (kill = t)}><Icon name="trash" size={18} /></button></div>{/each}</div>
      {:else}<div class="card empty"><Icon name="send" size={34} /><b>Aucune livraison</b>Le registre se remplit à chaque transmission.</div>{/if}
    {:else if page === 'rej' && tab === 'mark'}
      <Records view="rej" st={['produit', 'en_attente']} badge empty={['Aucune carte', 'Les cartes en attente ou produites arrivent ici.']} sts={[['', 'Produites et en attente'], ['produit', 'Produites'], ['en_attente', 'En attente']]}>
        {#snippet actions(ids, clear)}<button class="btn bad" onclick={() => start('reject', ids, clear)}><Icon name="reject" size={16} />Rejeter</button>{/snippet}
      </Records>
    {:else if page === 'rej' && tab === 'fix'}
      <Records view="rej" st={['rejete', 'en_reimp']} cols={[D.motif]} badge empty={['Aucun rejet en cours', 'Rien à réimprimer.']}>
        {#snippet actions(ids, clear)}<button class="btn" onclick={() => start('reprint', ids, clear)}><Icon name="print" size={16} />À réimprimer</button><button class="btn pri" onclick={() => start('reprinted', ids, clear)}><Icon name="check" size={16} />Réimprimées</button>{/snippet}
      </Records>
    {:else if page === 'rej'}
      <Records view="rej" scope="rejects" cols={[D.dr, D.motif, D.act]} badge empty={['Aucun rejet', 'Le registre garde tous les rejets, même réglés.']} />
    {:else if page === 'dup' && tab === 'todo'}
      <Records view="dup" scope="dup_pending" cols={[D.src]} empty={['Aucun doublon à décider', 'Ils arrivent ici après un import.']}>
        {#snippet actions(ids, clear)}<button class="btn" onclick={() => start('no', ids, clear)}>Pas un doublon</button><button class="btn bad" onclick={() => start('yes', ids, clear)}>Confirmer</button>{/snippet}
      </Records>
    {:else}
      <Records view="dup" scope="dup_all" cols={[D.di, D.dec, D.dm]} empty={['Registre vide', 'Tous les doublons trouvés sont gardés ici.']} />
    {/if}
  </div>
{/key}

{#if job}
  {@const j = J[job.kind]}
  <Sheet title={j.t} onclose={() => (job = null)}>
    <p class="sub intro">{plural(job.ids.length, 'carte sélectionnée', 'cartes sélectionnées')}.{#if j.uses}{' '}Le stock SRU baisse d'autant.{/if}</p>
    {#if j.uses && stock !== null && stock < job.ids.length}
      <div class="note amber"><Icon name="warn" /><span>{stock <= 0 ? "Le stock SRU est vide : rien ne sera déduit. Enregistrez d'abord une dotation dans Stock." : `Il ne reste que ${plural(stock, 'carte')} au SRU. Le stock deviendra négatif.`}</span></div>
    {/if}
    {#if job.kind === 'reject'}
      <Motif label="Motif du rejet" bind:value={motif} options={['Problème de TOPOCR', 'Problème de contact', 'Problème UV front', 'Erreur données biométriques', 'Photo non conforme', 'Numéro CAMU incorrect', "Défaut d'impression", 'Carte endommagée']} />
      <label class="field"><span>Action mise en place</span><select class="in" bind:value={action}><option value="">Choisir</option>{#each ['En attente de réimpression', 'Carte réimprimée', 'En attente de vérification', 'Dossier transmis à la DR', 'Changement de carte', 'Annulation définitive'] as o (o)}<option>{o}</option>{/each}</select></label>
    {:else if job.kind === 'yes' || job.kind === 'no'}
      <Motif label="Motif de la décision" bind:value={motif} options={['Numéro CAMU identique, doublon réel', "Changement d'entreprise, même assuré", 'Erreur de saisie dans le fichier source', 'Ayant droit enregistré en doublon']} />
    {:else if job.kind === 'send'}
      <label class="field"><span>Nom du réceptionnaire</span><input class="in" bind:value={recip} placeholder="Nom et prénom" /></label>
    {/if}
    {#if job.kind !== 'yes' && job.kind !== 'no'}<label class="field"><span>Date</span><input class="in" type="date" bind:value={date} max={today()} /></label>{/if}
    {#if job.kind !== 'produce' && job.kind !== 'reprinted'}<label class="field"><span>Observations</span><input class="in" bind:value={obs} placeholder="Facultatif" /></label>{/if}
    {#snippet actions()}<button class="btn" onclick={() => (job = null)}>Annuler</button><button class="btn {j.cls}" onclick={run} disabled={busy || (job?.kind === 'send' && !recip.trim()) || (job?.kind === 'reject' && !motif)}>{busy ? 'Enregistrement…' : j.b}</button>{/snippet}
  </Sheet>
{/if}
{#if edit}<Edit rec={edit} onclose={() => (edit = null)} />{/if}
{#if kill}
  <Sheet title="Retirer cette livraison ?" onclose={() => (kill = null)}>
    <p>La livraison de {plural(kill.nb, 'carte')} pour {kill.co} disparaît du registre. Les cartes restent « Transmises ».</p>
    {#snippet actions()}<button class="btn" onclick={() => (kill = null)}>Annuler</button><button class="btn bad" onclick={async () => { await act('delivery_delete', { id: kill.id }, 'Livraison retirée'); kill = null }}>Retirer</button>{/snippet}
  </Sheet>
{/if}

<style>
  .tabs { display: flex; gap: 4px; margin-bottom: 16px; overflow-x: auto; scrollbar-width: none }
  .tabs button { position: relative; padding: 8px 12px; color: var(--sub); white-space: nowrap; border-radius: 6px }
  .tabs button:hover { background: var(--hover) }
  .tabs .on { color: var(--text); font-weight: 600 }
  .tabs button::after { content: ''; position: absolute; left: 50%; right: 50%; bottom: 0; height: 3px; border-radius: 2px; background: var(--acc); transition: .25s var(--ease) }
  .tabs .on::after { left: 12px; right: 12px }
  .intro { margin-bottom: 14px }
  .rb { display: flex; gap: 12px; align-items: center; margin-bottom: 10px } .rb .in { max-width: 340px }
  .list > div { display: flex; align-items: center; gap: 14px; padding: 11px 16px; border-bottom: 1px solid var(--line) }
  .list > div:last-child { border: 0 }
  .list span:has(> b) { flex: 1; display: grid; min-width: 0 }
  .list b { font-weight: 600 } .list .sub { font-size: 13px }
  .list strong { font-size: 20px; font-weight: 600; min-width: 56px; color: var(--acc-text) }
  .mid { text-align: center; margin-top: 14px }
</style>
