-- CAMU Cartes : synchronisation chiffrée de bout en bout.
-- Le serveur ne voit que des blocs chiffrés. Aucun accès direct aux tables.
create table public.camu_spaces (
  id text primary key check (id ~ '^[0-9a-f]{32}$'),
  auth_hash text not null,
  seq bigint not null default 0,
  created_at timestamptz not null default now()
);
create table public.camu_docs (
  space text not null references public.camu_spaces(id) on delete cascade,
  key text not null check (length(key) = 64),
  seq bigint not null,
  ts bigint not null,
  dev text not null check (length(dev) <= 32),
  blob text not null check (length(blob) <= 16384),
  primary key (space, key)
);
create index camu_docs_space_seq on public.camu_docs (space, seq);
create table public.camu_pairs (
  id text primary key check (length(id) = 64),
  space text not null references public.camu_spaces(id) on delete cascade,
  blob text not null check (length(blob) <= 1024),
  expires_at timestamptz not null
);
create index camu_pairs_space on public.camu_pairs (space);
alter table public.camu_spaces enable row level security;
alter table public.camu_docs enable row level security;
alter table public.camu_pairs enable row level security;
revoke all on public.camu_spaces, public.camu_docs, public.camu_pairs from anon, authenticated;

create function public.camu_space_create(p_space text, p_auth text) returns void
language plpgsql security definer set search_path = '' as $$
begin
  if length(coalesce(p_auth,'')) <> 64 then raise exception 'camu_bad_request'; end if;
  if (select count(*) from public.camu_spaces where created_at > now() - interval '1 day') >= 20 then
    raise exception 'camu_too_many_spaces';
  end if;
  insert into public.camu_spaces(id, auth_hash)
  values (p_space, encode(sha256(convert_to(p_auth,'utf8')),'hex'));
end $$;

create function public.camu_push(p_space text, p_auth text, p_items jsonb) returns bigint
language plpgsql security definer set search_path = '' as $$
declare v_seq bigint; it jsonb; v_n bigint;
begin
  -- le verrou sur l'espace garantit un ordre de seq sans trou visible
  select seq into v_seq from public.camu_spaces
   where id = p_space and auth_hash = encode(sha256(convert_to(p_auth,'utf8')),'hex') for update;
  if not found then raise exception 'camu_denied'; end if;
  if jsonb_typeof(p_items) <> 'array' or jsonb_array_length(p_items) > 500 then
    raise exception 'camu_bad_request';
  end if;
  select count(*) into v_n from public.camu_docs where space = p_space;
  if v_n > 500000 then raise exception 'camu_space_full'; end if;
  for it in select * from jsonb_array_elements(p_items) loop
    v_seq := v_seq + 1;
    insert into public.camu_docs as d (space, key, seq, ts, dev, blob)
    values (p_space, it->>'key', v_seq, (it->>'ts')::bigint, it->>'dev', it->>'blob')
    on conflict (space, key) do update
      set seq = excluded.seq, ts = excluded.ts, dev = excluded.dev, blob = excluded.blob
      where (excluded.ts, excluded.dev) > (d.ts, d.dev);
  end loop;
  update public.camu_spaces set seq = v_seq where id = p_space;
  return v_seq;
end $$;

create function public.camu_pull(p_space text, p_auth text, p_since bigint, p_limit int default 500)
returns table(key text, seq bigint, ts bigint, dev text, blob text)
language plpgsql security definer set search_path = '' as $$
begin
  perform 1 from public.camu_spaces s
   where s.id = p_space and s.auth_hash = encode(sha256(convert_to(p_auth,'utf8')),'hex');
  if not found then raise exception 'camu_denied'; end if;
  return query select d.key, d.seq, d.ts, d.dev, d.blob from public.camu_docs d
   where d.space = p_space and d.seq > p_since order by d.seq limit least(greatest(p_limit,1),500);
end $$;

create function public.camu_pair_create(p_space text, p_auth text, p_id text, p_blob text) returns void
language plpgsql security definer set search_path = '' as $$
begin
  perform 1 from public.camu_spaces
   where id = p_space and auth_hash = encode(sha256(convert_to(p_auth,'utf8')),'hex');
  if not found then raise exception 'camu_denied'; end if;
  delete from public.camu_pairs where space = p_space or expires_at < now();
  insert into public.camu_pairs(id, space, blob, expires_at)
  values (p_id, p_space, p_blob, now() + interval '10 minutes');
end $$;

-- Un code ne sert qu'une fois.
create function public.camu_pair_take(p_id text) returns text
language plpgsql security definer set search_path = '' as $$
declare v text;
begin
  delete from public.camu_pairs where id = p_id and expires_at > now() returning blob into v;
  return v;
end $$;

create function public.camu_space_delete(p_space text, p_auth text) returns void
language plpgsql security definer set search_path = '' as $$
begin
  delete from public.camu_spaces
   where id = p_space and auth_hash = encode(sha256(convert_to(p_auth,'utf8')),'hex');
  if not found then raise exception 'camu_denied'; end if;
end $$;

revoke all on function public.camu_space_create(text,text), public.camu_push(text,text,jsonb),
  public.camu_pull(text,text,bigint,int), public.camu_pair_create(text,text,text,text),
  public.camu_pair_take(text), public.camu_space_delete(text,text) from public;
grant execute on function public.camu_space_create(text,text), public.camu_push(text,text,jsonb),
  public.camu_pull(text,text,bigint,int), public.camu_pair_create(text,text,text,text),
  public.camu_pair_take(text), public.camu_space_delete(text,text) to anon, authenticated;
