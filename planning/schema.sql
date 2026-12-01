-- Local SQLite schema for the mixer clone. Single user, no RLS needed.
pragma foreign_keys = on;

create table presets (
  id          integer primary key,
  name        text not null unique,
  created_at  integer not null default (unixepoch()),
  updated_at  integer not null default (unixepoch())
);

create table strips (
  id          integer primary key,
  preset_id   integer not null references presets(id) on delete cascade,
  idx         integer not null check (idx between 0 and 7), -- 0-4 hardware, 5-7 virtual
  kind        text not null check (kind in ('hardware','virtual')),
  name        text not null default '',                     -- user-renamable title
  device_id   text,
  intellipan_x real not null default 0 check (intellipan_x between -1 and 1),
  intellipan_y real not null default 0 check (intellipan_y between -1 and 1),
  reverb_send real not null default 0 check (reverb_send between 0 and 1),
  delay_send  real not null default 0 check (delay_send between 0 and 1),
  reverb_post integer not null default 0 check (reverb_post in (0,1)),
  delay_post  integer not null default 0 check (delay_post in (0,1)),
  ext_send1   real not null default 0,
  ext_send2   real not null default 0,
  mc          integer not null default 0 check (mc in (0,1)),  -- M.C. flag (meaning to verify in manual)
  gain_db     real not null default 0 check (gain_db between -60 and 12),
  mute        integer not null default 0 check (mute in (0,1)),
  solo        integer not null default 0 check (solo in (0,1)),
  mono        integer not null default 0 check (mono in (0,1)),
  pan         real not null default 0 check (pan between -1 and 1),
  eq_json     text not null default '{}',
  comp_json   text not null default '{}',
  gate_json   text not null default '{}',
  denoise     real not null default 0 check (denoise between 0 and 1),
  limiter_db  real,
  unique (preset_id, idx),
  check ((kind = 'hardware' and idx <= 4) or (kind = 'virtual' and idx >= 5))
);

create table buses (
  id          integer primary key,
  preset_id   integer not null references presets(id) on delete cascade,
  name        text not null check (name in ('A1','A2','A3','A4','A5','B1','B2','B3')),
  device_id   text,
  driver      text check (driver in ('WDM','KS','MME','ASIO')),
  gain_db     real not null default 0 check (gain_db between -60 and 12),
  mute        integer not null default 0 check (mute in (0,1)),
  mono        integer not null default 0 check (mono in (0,1)),
  mode        text not null default 'normal'
    check (mode in ('normal','upmix','stereo_repeat')),     -- master-section mode button (list to verify)
  fx_return   real not null default 0,
  eq_json     text not null default '{}',
  limiter_db  real,
  unique (preset_id, name),
  check (driver <> 'ASIO' or name = 'A1')
);

create table routes (
  strip_id integer not null references strips(id) on delete cascade,
  bus_id   integer not null references buses(id) on delete cascade,
  primary key (strip_id, bus_id)  -- row exists = routed
);
create index routes_bus_idx on routes (bus_id);

-- Remembered per-app volume/mute on virtual strips, keyed by executable name.
-- The live list of connected apps is runtime state and is not stored.
create table app_volumes (
  preset_id integer not null references presets(id) on delete cascade,
  app_exe   text not null,
  volume    real not null default 1 check (volume between 0 and 1),
  mute      integer not null default 0 check (mute in (0,1)),
  primary key (preset_id, app_exe)
);

-- Special FX panel: one row per preset (reverb/delay settings).
create table special_fx (
  preset_id     integer primary key references presets(id) on delete cascade,
  reverb_on     integer not null default 0 check (reverb_on in (0,1)),
  reverb_params text not null default '{}',   -- type, dry, wet, pre-delay, early refl, decay, preset, eq
  delay_on      integer not null default 0 check (delay_on in (0,1)),
  delay_params  text not null default '{}'
);

-- Last used player/recorder file and record target; no audio is stored in the DB.
create table recorder_state (
  id           integer primary key check (id = 1),
  last_file    text,
  record_bus   text check (record_bus in ('A1','A2','A3','A4','A5','B1','B2','B3')),
  output_dir   text
);

create table devices_seen (
  device_id    text primary key,
  name         text not null,
  driver       text not null,
  max_channels integer,
  last_seen_at integer not null
);

create table midi_mappings (
  id          integer primary key,
  preset_id   integer not null references presets(id) on delete cascade,
  control_ref text not null,        -- e.g. 'strip:2:gain'
  midi_msg    text not null,        -- channel/type/number
  unique (preset_id, control_ref)
);
create index midi_mappings_preset_idx on midi_mappings (preset_id);

create table settings (
  key   text primary key,           -- sample_rate, buffer_frames, sync_delay_ms, internal_clock, exclusive_mode
  value text not null
);
