<script lang="ts">
  import { app, summaries, call, callShared, refreshInfo } from '../lib/api.svelte';
  import { useLoad } from '../lib/load.svelte';
  import { route } from '../lib/router.svelte';
  import { t, tx, tn, locale } from '../lib/i18n/index.svelte';
  import { year, fmtDateShort } from '../lib/format';
  import { collator, search } from '../lib/text';
  import Avatar from '../lib/components/Avatar.svelte';
  import UserPlus from '../lib/icons/UserPlus.svelte';
  import FamilyTimeline from '../lib/components/FamilyTimeline.svelte';
  import { toast, confirmDialog, promptDialog } from '../lib/ui.svelte';
  import { errorText } from '../lib/errors';
  import { filterFields, operators, needsValue, forEngine } from '../lib/peoplefilter';
  import { eventSuggestions } from '../lib/eventtypes';
  import Plus from '../lib/icons/Plus.svelte';
  import X from '../lib/icons/X.svelte';
  import CaretDown from '../lib/icons/CaretDown.svelte';
  import CaretUp from '../lib/icons/CaretUp.svelte';
  import type { Summary, ClanInfo, FilterRule, PeopleFilter } from '../lib/types';

  const viewer = $derived(!!app.info?.viewer);
  const people = useLoad(() => summaries());
  const clans = useLoad(() => call<ClanInfo[]>('clans.list'));

  let q = $state(route.query.q || '');
  let clan = $state(route.query.clan || '');
  let gender = $state('');
  let life = $state('');
  let status = $state('');
  // advanced filter (editors): conditions on standard and custom fields
  let rules = $state<FilterRule[]>([]);
  let any = $state(false);
  let advOpen = $state(false);
  let savedName = $state('');
  /** People meeting the conditions, from the engine (null: no conditions). */
  let picked = $state.raw<Set<number> | null>(null);
  let eventNames = $state.raw<string[]>([]);
  const fields = $derived(filterFields(app.settings?.custom_schema || []));
  const saved = $derived(app.settings?.people_filters || []);
  const activeRules = $derived(viewer ? [] : forEngine(rules, fields));
  // the engine tests the conditions (all fields, also notes and events); asked
  // again after every change of the tree, a moment after the last keystroke
  let seq = 0;
  $effect(() => {
    const list = activeRules;
    const anyOf = any;
    void app.version;
    const n = ++seq;
    if (!list.length) {
      picked = null;
      return;
    }
    const timer = setTimeout(() => {
      call<number[]>('people.filter', { rules: list, any: anyOf }).then(
        (ids) => n === seq && (picked = new Set(ids)),
        (e) => toast(errorText(e), 'error'),
      );
    }, 150);
    return () => clearTimeout(timer);
  });
  $effect(() => {
    if (!advOpen || viewer) return;
    void app.version;
    callShared<string[]>('events.names').then((v) => (eventNames = eventSuggestions(v)), () => {});
  });
  function addRule() {
    const f = fields.find((x) => x.key === 'occupation') || fields[0];
    rules = [...rules, { field: f.key, op: operators(f.kind)[0][0], value: '' }];
  }
  function setField(i: number, key: string) {
    const f = fields.find((x) => x.key === key);
    const ops = operators(f?.kind || 'text');
    const r = rules[i];
    rules[i] = { field: key, op: ops.some((o) => o[0] === r.op) ? r.op : ops[0][0], value: f?.kind === 'choice' && !f.options?.includes(r.value) ? '' : r.value };
  }
  function applySaved(name: string) {
    const f = saved.find((x) => x.name === name);
    if (!f) return;
    q = f.q;
    clan = f.clan;
    gender = f.gender;
    life = f.life;
    status = f.status;
    any = f.any;
    rules = f.rules.map((r) => ({ ...r }));
    advOpen = !!rules.length;
    savedName = f.name;
  }
  async function storeFilters(list: PeopleFilter[]) {
    await call('settings.save', { settings: { ...app.settings!, people_filters: list } });
    await refreshInfo();
  }
  async function saveFilter() {
    const name = (await promptDialog(t('Save filter'), t('Name of the filter'), savedName, t('Save')))?.trim();
    if (!name) return;
    const f: PeopleFilter = { name, q, clan, gender, life, status, any, rules: forEngine(rules, fields) };
    try {
      await storeFilters([...saved.filter((x) => x.name !== name), f].sort((a, b) => a.name.localeCompare(b.name)));
      savedName = name;
      toast(t('Filter saved'));
    } catch (e) {
      toast(errorText(e), 'error');
    }
  }
  async function deleteFilter() {
    if (!savedName || !(await confirmDialog(t('Delete the saved filter “%s”?', savedName), '', t('Delete'), true))) return;
    try {
      await storeFilters(saved.filter((x) => x.name !== savedName));
      savedName = '';
    } catch (e) {
      toast(errorText(e), 'error');
    }
  }
  let sort = $state(app.settings?.sort_order || 'name_asc');
  let page = $state(1);
  type View = 'timeline' | 'grid' | 'list';
  let view = $state<View>(load('myroots-people-view', 'grid') as View);
  const per = $derived(Math.max(10, app.settings?.people_per_page || 50));

  function load(k: string, d: string) {
    try {
      return localStorage.getItem(k) || d;
    } catch {
      return d;
    }
  }
  function setView(v: View) {
    view = v;
    try {
      localStorage.setItem('myroots-people-view', v);
    } catch {
      /* ignore */
    }
  }

  const filtered = $derived.by(() => {
    const coll = collator(locale());
    let list = search(people.data || [], 'people', (p) => `${p.name} ${p.maiden_name} ${p.birth_place} ${p.death_place} ${p.occupation} ${p.years} ${p.death_cause || ''} ${p.residence || ''} ${p.nickname || ''}`, q, Infinity, (p) => !p.anon);
    if (clan) list = list.filter((p) => (clan === '-' ? !p.clans.length : p.clans.includes(clan)));
    if (gender) list = list.filter((p) => (gender === 'U' ? p.gender !== 'M' && p.gender !== 'F' : p.gender === gender));
    if (life) list = list.filter((p) => (life === 'living' ? p.living : !p.living));
    if (status) list = list.filter((p) => p.status === status);
    if (picked) list = list.filter((p) => picked!.has(p.id));
    const by = (p: Summary) => year(p.birth_date) ?? 99999;
    const surname = (a: Summary, b: Summary) => coll.compare(a.last_name || a.name, b.last_name || b.name) || coll.compare(a.first_name, b.first_name);
    const sorters: Record<string, (a: Summary, b: Summary) => number> = {
      name_asc: surname,
      name_desc: (a, b) => surname(b, a),
      first_asc: (a, b) => coll.compare(a.name, b.name),
      newest: (a, b) => b.updated - a.updated,
      birth_asc: (a, b) => by(a) - by(b) || surname(a, b),
      birth_desc: (a, b) => (year(b.birth_date) ?? -1) - (year(a.birth_date) ?? -1) || surname(a, b),
    };
    return [...list].sort(sorters[sort] || surname);
  });

  $effect(() => {
    void q;
    void clan;
    void gender;
    void life;
    void status;
    void picked;
    void sort;
    page = 1;
  });

  const pages = $derived(Math.max(1, Math.ceil(filtered.length / per)));
  const shown = $derived(filtered.slice((page - 1) * per, page * per));
  const active = $derived(!!(q || clan || gender || life || status || activeRules.length));

  function clear() {
    q = clan = gender = life = status = savedName = '';
    rules = [];
    any = false;
  }

  function dates(p: Summary) {
    const b = p.birth_date ? `* ${fmtDateShort(p.birth_date)}` : '';
    const d = p.death_date ? `† ${fmtDateShort(p.death_date)}` : '';
    return [b, d].filter(Boolean).join('  ');
  }
</script>

<div class="page">
  <div class="page-head">
    <div>
      <h1>{t('People')}</h1>
      {#if people.data}<p class="lead">{tn('%d person', '%d people', filtered.length)}</p>{/if}
    </div>
    <div class="actions">
      <div class="seg" role="group" aria-label={t('View')}>
        <button class="btn ghost" aria-pressed={view === 'timeline'} onclick={() => setView('timeline')}>{tx('view', 'Timeline')}</button>
        <button class="btn ghost" aria-pressed={view === 'grid'} onclick={() => setView('grid')}>{tx('view', 'Album')}</button>
        <button class="btn ghost" aria-pressed={view === 'list'} onclick={() => setView('list')}>{t('List')}</button>
      </div>
      {#if !viewer}<a class="btn primary" href="#/person/new"><UserPlus size={17} /> {t('Add person')}</a>{/if}
    </div>
  </div>

  <div class="filters">
    <input type="search" class="q" placeholder={t('Search…')} bind:value={q} aria-label={t('Search…')} />
    {#if clans.data?.length}
      <select bind:value={clan} aria-label={t('Clan')}>
        <option value="">{t('All clans')}</option>
        {#each clans.data as c (c.name)}<option value={c.name}>{c.name} ({c.count})</option>{/each}
        <option value="-">{t('No clan')}</option>
      </select>
    {/if}
    <select bind:value={gender} aria-label={t('Gender')}>
      <option value="">{t('All')}</option>
      <option value="M">{t('Men')}</option>
      <option value="F">{t('Women')}</option>
      <option value="U">{tx('gender', 'Unknown')}</option>
    </select>
    <select bind:value={life} aria-label={t('Living')}>
      <option value="">{t('Living and deceased')}</option>
      <option value="living">{t('Living')}</option>
      <option value="dead">{t('Deceased')}</option>
    </select>
    {#if !viewer}
      <select bind:value={status} aria-label={t('Status')}>
        <option value="">{t('Any status')}</option>
        <option value="published">{t('Published')}</option>
        <option value="draft">{t('Draft')}</option>
        <option value="private">{t('Private')}</option>
      </select>
    {/if}
    {#if view !== 'timeline'}<select bind:value={sort} aria-label={t('Sort by')}>
      <option value="name_asc">{t('Surname A–Z')}</option>
      <option value="name_desc">{t('Surname Z–A')}</option>
      <option value="first_asc">{t('First name A–Z')}</option>
      <option value="birth_asc">{t('Oldest first')}</option>
      <option value="birth_desc">{t('Youngest first')}</option>
      <option value="newest">{t('Recently edited')}</option>
    </select>{/if}
    {#if !viewer}
      {#if saved.length}
        <select value={savedName} onchange={(e) => applySaved(e.currentTarget.value)} aria-label={t('Saved filters')}>
          <option value="" disabled>{t('Saved filters')}</option>
          {#each saved as f (f.name)}<option value={f.name}>{f.name}</option>{/each}
        </select>
      {/if}
      <button class="btn ghost sm more" aria-expanded={advOpen} onclick={() => (advOpen = !advOpen, advOpen && !rules.length && addRule())}>
        {t('More filters')}{#if activeRules.length}<span class="count">{activeRules.length}</span>{/if}
        {#if advOpen}<CaretUp size={14} />{:else}<CaretDown size={14} />{/if}
      </button>
    {/if}
    {#if active}<button class="btn ghost sm" onclick={clear}>{t('Clear filters')}</button>{/if}
  </div>

  {#if advOpen && !viewer}
    <section class="panel adv" aria-label={t('More filters')}>
      {#if rules.length > 1}
        <label class="match">
          <select bind:value={any} aria-label={t('Match')}>
            <option value={false}>{t('All conditions must match')}</option>
            <option value={true}>{t('Any condition may match')}</option>
          </select>
        </label>
      {/if}
      {#each rules as r, i (i)}
        {@const f = fields.find((x) => x.key === r.field)}
        <div class="rule">
          <select value={r.field} onchange={(e) => setField(i, e.currentTarget.value)} aria-label={t('Field')}>
            {#each [...new Set(fields.map((x) => x.group))] as g}
              <optgroup label={g}>
                {#each fields.filter((x) => x.group === g) as x (x.key)}<option value={x.key}>{x.label}</option>{/each}
              </optgroup>
            {/each}
          </select>
          <select bind:value={r.op} aria-label={t('Condition')}>
            {#each operators(f?.kind || 'text') as [op, label]}<option value={op}>{label}</option>{/each}
          </select>
          {#if needsValue(r.op)}
            {#if f?.kind === 'choice'}
              <select bind:value={r.value} aria-label={t('Value')}>
                <option value="">{t('Choose…')}</option>
                {#each f.options || [] as o}<option value={o}>{o}</option>{/each}
              </select>
            {:else if f?.suggest}
              <input type="text" bind:value={r.value} list="pf-events" placeholder={t('Value')} aria-label={t('Value')} />
            {:else}
              <input type="text" inputmode={r.op === 'before' || r.op === 'after' ? 'numeric' : 'text'} bind:value={r.value} placeholder={r.op === 'before' || r.op === 'after' ? '1900' : t('Value')} aria-label={t('Value')} />
            {/if}
          {/if}
          <button class="btn ghost icon sm" onclick={() => (rules = rules.filter((_, k) => k !== i))} aria-label={t('Remove')} title={t('Remove')}><X size={15} /></button>
        </div>
      {/each}
      <datalist id="pf-events">{#each eventNames as n}<option value={n}></option>{/each}</datalist>
      <div class="adv-btns">
        <button class="btn sm" onclick={addRule}><Plus size={15} /> {t('Add condition')}</button>
        {#if active}<button class="btn sm ghost" onclick={saveFilter}>{t('Save filter…')}</button>{/if}
        {#if savedName && saved.some((x) => x.name === savedName)}<button class="btn sm ghost danger" onclick={deleteFilter}>{t('Delete saved filter')}</button>{/if}
      </div>
    </section>
  {/if}

  {#if people.data && !people.data.length}
    <div class="panel empty">
      <h2>{t('No people yet')}</h2>
      {#if !viewer}<a class="btn primary" href="#/person/new">{t('Add the first person')}</a>{/if}
    </div>
  {:else if people.data && !filtered.length}
    <div class="panel empty">{t('No results.')}</div>
  {:else if view === 'timeline'}
    <section class="panel tlp"><FamilyTimeline only={active ? new Set(filtered.map((p) => String(p.id))) : null} /></section>
  {:else if view === 'list'}
    <div class="list">
      {#each shown as p (p.id)}
        <a class="row" href="#/person/{p.id}">
          <Avatar photo={p.photo} name={p.name} gender={p.gender} size={42} />
          <span class="grow">
            <span class="title name">
              {p.name}
              {#if p.maiden_name}<span class="muted maiden">({t('née %s', p.maiden_name)})</span>{/if}
            </span>
            <span class="sub"><bdi>{dates(p)}</bdi>{#if p.birth_place}<span class="faint"> · {p.birth_place}</span>{/if}</span>
            {#if p.death_cause || p.residence}
              <span class="sub faint">
                {#if p.death_cause}<span title={t('Cause of death')}>† {p.death_cause}</span>{/if}{#if p.death_cause && p.residence}<span> · </span>{/if}{#if p.residence}<span title={t('Address')}>{p.residence}</span>{/if}
              </span>
            {/if}
          </span>
          <span class="tags">
            {#each p.clans.slice(0, 2) as c}<span class="tag heirloom">{c}</span>{/each}
            {#if p.status !== 'published'}<span class="tag warn">{p.status === 'draft' ? t('Draft') : t('Private')}</span>{/if}
            {#if p.living && !viewer}<span class="tag ok">{t('Living')}</span>{/if}
          </span>
        </a>
      {/each}
    </div>
  {:else}
    <div class="album">
      {#each shown as p (p.id)}
        <a class="tile" href="#/person/{p.id}">
          <span class="pic">
            <Avatar photo={p.photo} name={p.name} gender={p.gender} fill />
            {#if p.status !== 'published' && !viewer}<span class="tag warn flag">{p.status === 'draft' ? t('Draft') : t('Private')}</span>{/if}
            {#if p.photo && p.birth_place}<span class="glass where">{p.birth_place.split(',')[0]}</span>{/if}
          </span>
          <span class="nm">{p.name}</span>
          <span class="meta"><bdi>{p.years}</bdi>{#if p.maiden_name}<span class="faint"> · {t('née %s', p.maiden_name)}</span>{/if}</span>
          {#if p.clans.length}<span class="meta faint">{p.clans[0]}</span>{/if}
        </a>
      {/each}
    </div>
  {/if}

  {#if pages > 1 && view !== 'timeline'}
    <div class="pager">
      <button class="btn sm" disabled={page <= 1} onclick={() => (page--, scrollTo({ top: 0 }))}>{t('Previous')}</button>
      <span class="small muted">{t('Page %1$d of %2$d', page, pages)}</span>
      <button class="btn sm" disabled={page >= pages} onclick={() => (page++, scrollTo({ top: 0 }))}>{t('Next')}</button>
    </div>
  {/if}
</div>

<style>
  .filters {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin-bottom: 20px;
  }
  .filters select {
    width: auto;
    flex: 0 1 auto;
    background-color: var(--surface);
    border-radius: 999px;
    min-height: 40px;
    padding-block: 7px;
    box-shadow: var(--shadow);
  }
  .filters select:hover {
    box-shadow: var(--shadow-raised);
  }
  .filters .more {
    min-height: 40px;
    gap: 6px;
  }
  .count {
    display: inline-grid;
    place-items: center;
    min-width: 20px;
    height: 20px;
    padding: 0 6px;
    border-radius: 999px;
    background: var(--ink);
    color: #fff;
    font-size: 0.78rem;
  }
  .adv {
    display: grid;
    gap: 10px;
    margin-bottom: 20px;
  }
  .adv .rule {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    align-items: center;
  }
  .adv .rule select,
  .adv .rule input,
  .adv .match select {
    width: auto;
    flex: 0 1 240px;
    min-width: 0;
  }
  .adv .rule > :nth-child(3):not(.btn) {
    flex: 1 1 200px;
  }
  .adv .match select {
    flex: 0 1 auto;
  }
  .adv .rule .btn {
    flex: none;
  }
  .adv-btns {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .filters .q {
    flex: 1 1 240px;
    background: var(--surface);
    border-radius: 999px;
    padding-inline: 18px;
    box-shadow: var(--shadow);
  }
  .seg {
    display: flex;
    gap: 2px;
    background: var(--surface-2);
    border-radius: 999px;
    padding: 3px;
  }
  .seg .btn {
    min-height: 34px;
    padding: 4px 14px;
    font-size: 0.92rem;
  }
  .tlp {
    border-radius: 28px;
    padding: 18px 22px 20px;
  }
  .seg .btn[aria-pressed='true'] {
    background: var(--surface);
    color: var(--ink);
    box-shadow: 0 1px 3px rgba(23, 32, 27, 0.1);
  }
  .title,
  .sub {
    display: block;
  }
  .maiden {
    font-size: 0.86rem;
    font-weight: 400;
  }
  .tags {
    display: flex;
    gap: 4px;
    flex-wrap: wrap;
    justify-content: flex-end;
  }
  /* Family album: the portrait leads, the caption sits under it. */
  .album {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(150px, 1fr));
    gap: 26px 18px;
  }
  .tile {
    display: flex;
    flex-direction: column;
    gap: 1px;
    min-width: 0;
    text-decoration: none;
    color: var(--text);
  }
  .pic {
    position: relative;
    display: block;
    container-type: inline-size;
    margin-bottom: 10px;
    border-radius: var(--radius-lg);
    overflow: hidden;
  }
  .pic :global(img) {
    transition: transform 0.6s cubic-bezier(0.2, 0.7, 0.2, 1);
  }
  .tile:hover .pic :global(img) {
    transform: scale(1.04);
  }
  .where {
    position: absolute;
    inset-inline-start: 8px;
    bottom: 8px;
    max-width: calc(100% - 16px);
    overflow: hidden;
    text-overflow: ellipsis;
    font-size: 0.75rem;
    padding: 4px 10px;
  }
  .flag {
    position: absolute;
    top: 10px;
    inset-inline-start: 10px;
    background: var(--surface);
  }
  .tile .nm {
    font-weight: 620;
    line-height: 1.25;
    letter-spacing: -0.01em;
    overflow-wrap: anywhere;
  }
  .tile .meta {
    font-size: 0.87rem;
    color: var(--muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .pager {
    display: flex;
    gap: 12px;
    align-items: center;
    justify-content: center;
    margin-top: 22px;
  }
  @media (max-width: 640px) {
    .tags {
      display: none;
    }
    .filters select {
      flex: 1 1 45%;
    }
    .album {
      grid-template-columns: repeat(3, minmax(0, 1fr));
      gap: 18px 10px;
    }
    .album :global(.av.fill) {
      aspect-ratio: 1;
      border-radius: var(--radius);
    }
    .pic {
      border-radius: var(--radius);
      margin-bottom: 7px;
    }
    .tile .nm {
      font-size: 0.9rem;
    }
    .tile .meta {
      font-size: 0.8rem;
    }
  }
</style>
