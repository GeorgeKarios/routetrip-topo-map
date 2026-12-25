//! Farm tracks, paths and streams for RouteTrip Topo at zoom 12 and 13: `GET /tiles/detail/v1/{z}/{x}/{y}.pbf`.
//!
//! OpenFreeMap's tiles hold most tracks and paths only at z14, so a style alone cannot show them on an overview.
//! This joins the z14 tiles into one small tile: a z13 tile
//! from its four z14 tiles, a z12 tile from its four finished z13 tiles. Only outdoor lines and the few properties
//! the style reads are kept, so an overview stays light.
//!
//! Requests use one fixed upstream, checked numbers, no redirects, a size cap, few
//! requests at once, a daily budget, and the shared tile cache with its miss rate limit. An expired tile is served
//! while the upstream is down.
use crate::task;
use crate::{
    helpers::{RETRY_SOON, digits, not_found},
    tilecache::TileCache,
};
use axum::{
    extract::{Path, State, rejection::PathRejection},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use reqwest as net;
use std::time::{SystemTime, UNIX_EPOCH};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::sync::Semaphore;

/// OpenFreeMap's TileJSON; it names the current weekly build. OPENFREEMAP_URL overrides it.
pub const PLANET: &str = "https://tiles.openfreemap.org/planet";

/// The zooms made here; the z14 tiles they are made from draw themselves.
const ZOOMS: std::ops::RangeInclusive<u8> = 12..=13;
/// Bumped when the kept lines or properties change, so no old tile is reused (map style: `/tiles/detail/v1/`).
const VERSION: &str = "v1";
/// Upstream requests at once: one z12 tile needs 16.
const UPSTREAM: usize = 8;
/// One upstream request, start to finish, waiting for its turn included.
const UPSTREAM_TIMEOUT: Duration = Duration::from_secs(12);
/// A z14 city tile is a few hundred kilobytes.
const MAX_TILE_BYTES: usize = 4 << 20;
/// z14 tiles asked for per UTC day: about 1,200 new z12 tiles, far more than a day's planning, and a ceiling on what
/// a stranger can make this server ask of a free service.
const DAILY_MAX: u32 = 20_000;
const DAY: u64 = 86_400;
/// How long a finished tile is fresh, and how long the current build's name is trusted (OpenFreeMap builds weekly).
const TILE_TTL: u64 = 7 * DAY;
const BUILD_TTL: u64 = DAY;
/// How long to wait before asking for the build again after a failure.
const BUILD_RETRY: u64 = 60;

// ---------- Vector tiles (protobuf), only as much as the merge needs ----------

fn read_varint(b: &[u8], i: &mut usize) -> Option<u64> {
    let mut n = 0u64;
    for shift in (0..64).step_by(7) {
        let x = *b.get(*i)?;
        *i += 1;
        n |= u64::from(x & 0x7F) << shift;
        if x < 0x80 {
            return Some(n);
        }
    }
    None
}
fn varint(out: &mut Vec<u8>, mut n: u64) {
    while n > 0x7F {
        out.push(n as u8 | 0x80);
        n >>= 7;
    }
    out.push(n as u8);
}
fn number(out: &mut Vec<u8>, tag: u64, n: u64) {
    varint(out, tag << 3);
    varint(out, n);
}
fn bytes(out: &mut Vec<u8>, tag: u64, b: &[u8]) {
    varint(out, tag << 3 | 2);
    varint(out, b.len() as u64);
    out.extend_from_slice(b);
}
fn zigzag(n: i64) -> u64 {
    (n << 1 ^ n >> 63) as u64
}
fn unzigzag(n: u64) -> i64 {
    (n >> 1) as i64 ^ -((n & 1) as i64)
}

#[derive(Clone, Copy)]
enum Value<'a> {
    Number(u64),
    Bytes(&'a [u8]),
}
impl<'a> Value<'a> {
    fn bytes(self) -> &'a [u8] {
        match self {
            Value::Bytes(b) => b,
            Value::Number(_) => &[],
        }
    }
    fn number(self) -> u64 {
        match self {
            Value::Number(n) => n,
            Value::Bytes(_) => 0,
        }
    }
}

/// A message's fields in order; None when the bytes aren't one.
fn fields(b: &[u8]) -> Option<Vec<(u64, Value<'_>)>> {
    let (mut i, mut out) = (0, vec![]);
    while i < b.len() {
        let key = read_varint(b, &mut i)?;
        let len = match key & 7 {
            0 => {
                out.push((key >> 3, Value::Number(read_varint(b, &mut i)?)));
                continue;
            }
            1 => 8,
            2 => usize::try_from(read_varint(b, &mut i)?).ok()?,
            5 => 4,
            _ => return None,
        };
        let end = i.checked_add(len)?;
        out.push((key >> 3, Value::Bytes(b.get(i..end)?)));
        i = end;
    }
    Some(out)
}

/// The layers kept, and the properties the Topo style reads from them.
const LAYERS: [&str; 2] = ["transportation", "waterway"];
const PROPS: [&[u8]; 6] = [
    b"class",
    b"subclass",
    b"surface",
    b"bicycle",
    b"brunnel",
    b"intermittent",
];

/// A kept line: its properties as (key, encoded value), and its encoded geometry.
struct Way<'a> {
    layer: usize,
    props: Vec<(&'a [u8], &'a [u8])>,
    geometry: &'a [u8],
}

/// The outdoor lines of one tile; None when it isn't a vector tile of this extent.
fn ways(tile: &[u8], extent: u64) -> Option<Vec<Way<'_>>> {
    let mut out = vec![];
    for (tag, layer) in fields(tile)? {
        let l = fields(layer.bytes())?;
        let all = |t: u64| l.iter().filter(move |f| f.0 == t).map(|f| f.1);
        let name = all(1).next()?.bytes();
        let Some(which) = LAYERS.iter().position(|n| tag == 3 && n.as_bytes() == name) else {
            continue;
        };
        if all(5).next().map_or(4096, Value::number) != extent {
            return None;
        }
        let keys: Vec<_> = all(3).map(Value::bytes).collect();
        let vals: Vec<_> = all(4).map(Value::bytes).collect();
        for f in all(2) {
            let f = fields(f.bytes())?;
            let get = |t: u64| f.iter().find(|x| x.0 == t).map(|x| x.1);
            let (Some(2), Some(tags), Some(geometry)) = (get(3).map(Value::number), get(2), get(4))
            else {
                continue; // not a line
            };
            let (tags, mut i, mut props) = (tags.bytes(), 0, vec![]);
            while i < tags.len() {
                let k = *keys.get(usize::try_from(read_varint(tags, &mut i)?).ok()?)?;
                let v = *vals.get(usize::try_from(read_varint(tags, &mut i)?).ok()?)?;
                if PROPS.contains(&k) {
                    props.push((k, v));
                }
            }
            // A string value is field 1: "\x0A", its length, the text.
            let outdoor = |v: &[u8]| matches!(v, b"\x0A\x05track" | b"\x0A\x04path");
            if which == 1 || props.iter().any(|(k, v)| *k == b"class" && outdoor(v)) {
                out.push(Way {
                    layer: which,
                    props,
                    geometry: geometry.bytes(),
                });
            }
        }
    }
    Some(out)
}

/// A way's geometry moved by (dx, dy). Points are steps from the one before, so only the first one changes.
fn moved(geometry: &[u8], dx: i64, dy: i64) -> Option<Vec<u8>> {
    let (mut i, mut out) = (0, Vec::with_capacity(geometry.len() + 4));
    varint(&mut out, read_varint(geometry, &mut i)?);
    for d in [dx, dy] {
        let at = unzigzag(read_varint(geometry, &mut i)?);
        varint(&mut out, zigzag(at.checked_add(d)?));
    }
    out.extend_from_slice(&geometry[i..]);
    Some(out)
}

/// The number of `v` in `list`, added when it is new.
fn index<'a>(seen: &mut HashMap<&'a [u8], u64>, list: &mut Vec<&'a [u8]>, v: &'a [u8]) -> u64 {
    *seen.entry(v).or_insert_with(|| {
        list.push(v);
        list.len() as u64 - 1
    })
}

/// Joins the four children (NW, NE, SW, SE; each `extent` units wide) of a tile into it, with the outdoor lines only.
/// The answer is twice `extent` wide, so no detail is lost. False when a child was missing or unreadable: its part
/// of the tile is then empty.
pub fn merge(kids: &[Option<Vec<u8>>; 4], extent: u64) -> (Vec<u8>, bool) {
    #[derive(Default)]
    struct Layer<'a> {
        ways: Vec<u8>,
        keys: Vec<&'a [u8]>,
        vals: Vec<&'a [u8]>,
        key_at: HashMap<&'a [u8], u64>,
        val_at: HashMap<&'a [u8], u64>,
    }
    let mut layers: [Layer; 2] = Default::default();
    let mut whole = true;
    for (n, kid) in kids.iter().enumerate() {
        let (dx, dy) = (
            (n as u64 % 2 * extent) as i64,
            (n as u64 / 2 * extent) as i64,
        );
        let read = kid.as_deref().and_then(|k| ways(k, extent));
        let Some(kept) = read else {
            whole = false;
            continue;
        };
        for w in kept {
            let Some(geometry) = moved(w.geometry, dx, dy) else {
                continue;
            };
            let l = &mut layers[w.layer];
            let mut tags = vec![];
            for (k, v) in w.props {
                varint(&mut tags, index(&mut l.key_at, &mut l.keys, k));
                varint(&mut tags, index(&mut l.val_at, &mut l.vals, v));
            }
            let mut f = Vec::with_capacity(tags.len() + geometry.len() + 8);
            bytes(&mut f, 2, &tags);
            number(&mut f, 3, 2);
            bytes(&mut f, 4, &geometry);
            bytes(&mut l.ways, 2, &f);
        }
    }
    let mut out = vec![];
    for (name, l) in LAYERS
        .iter()
        .zip(&layers)
        .filter(|(_, l)| !l.ways.is_empty())
    {
        let mut b = vec![];
        bytes(&mut b, 1, name.as_bytes());
        b.extend_from_slice(&l.ways);
        l.keys.iter().for_each(|k| bytes(&mut b, 3, k));
        l.vals.iter().for_each(|v| bytes(&mut b, 4, v));
        number(&mut b, 5, extent * 2);
        number(&mut b, 15, 2);
        bytes(&mut out, 3, &b);
    }
    (out, whole)
}

// ---------- Making and keeping the tiles ----------

/// A detail tile. Incomplete (a part couldn't be fetched, or an old copy): shown, but asked for again soon.
pub struct Made {
    pub bytes: Vec<u8>,
    pub complete: bool,
}

pub struct Detail {
    http: net::Client,
    planet: String,
    cache: Arc<TileCache>,
    upstream: Semaphore,
    daily_max: u32,
    /// (day, z14 tiles asked for that day).
    spent: Mutex<(u64, u32)>,
    /// Until when the build's tile URL is trusted, and the URL (None when it was never found).
    build: tokio::sync::Mutex<(u64, Option<String>)>,
    /// Seconds since 1970, given the real time; changed in tests.
    clock: fn(u64) -> u64,
}

impl Detail {
    /// `http` must not follow redirects.
    pub fn new(http: net::Client, planet: String, cache: Arc<TileCache>) -> Detail {
        Detail {
            http,
            planet,
            cache,
            upstream: Semaphore::new(UPSTREAM),
            daily_max: DAILY_MAX,
            spent: Mutex::new((0, 0)),
            build: Default::default(),
            clock: |t| t,
        }
    }

    fn now(&self) -> u64 {
        let t = SystemTime::now().duration_since(UNIX_EPOCH);
        (self.clock)(t.map_or(0, |d| d.as_secs()))
    }

    /// The tile (z 12 or 13); None when nothing of it can be had right now.
    pub async fn tile(&self, z: u8, x: u32, y: u32) -> Option<Made> {
        let rel = format!("detail-{VERSION}/{z}/{x}/{y}.pbf");
        // On disk: until when it is fresh (8 bytes), then the tile.
        let kept = self.cache.read(&rel).await.and_then(|f| {
            let (until, tile) = f.split_first_chunk::<8>()?;
            Some((u64::from_le_bytes(*until), tile.to_vec()))
        });
        let old = match kept {
            Some((until, bytes)) if until > self.now() => {
                return Some(Made {
                    bytes,
                    complete: true,
                });
            }
            other => other.map(|(_, bytes)| Made {
                bytes,
                complete: false,
            }),
        };
        let kid = |n: u32| (x * 2 + n % 2, y * 2 + n / 2);
        let (kids, extent) = if z == 13 {
            if !self.cache.allow_miss() {
                return old;
            }
            let get = |n| {
                let (x, y) = kid(n);
                self.fetch(x, y)
            };
            (tokio::join!(get(0), get(1), get(2), get(3)), 4096)
        } else {
            let get = |n| async move {
                let (x, y) = kid(n);
                let made = Box::pin(self.tile(13, x, y)).await?;
                Some((made.bytes, made.complete))
            };
            let k = tokio::join!(get(0), get(1), get(2), get(3));
            (k, 8192)
        };
        let kids = [kids.0, kids.1, kids.2, kids.3];
        if kids.iter().all(Option::is_none) {
            return old;
        }
        let whole = kids.iter().flatten().all(|k| k.1);
        let kids = kids.map(|k| k.map(|k| k.0));
        let (bytes, joined) = task::spawn_blocking(move || merge(&kids, extent))
            .await
            .ok()?;
        let complete = whole && joined;
        if !complete && old.is_some() {
            return old;
        }
        if complete {
            let mut file = (self.now().saturating_add(TILE_TTL)).to_le_bytes().to_vec();
            file.extend_from_slice(&bytes);
            self.cache.write(&rel, &file).await;
        }
        Some(Made { bytes, complete })
    }

    /// One z14 tile from upstream (empty when it has none there), always whole; None when it can't be had.
    async fn fetch(&self, x: u32, y: u32) -> Option<(Vec<u8>, bool)> {
        let get = async {
            let url = self.build().await?;
            let _turn = self.upstream.acquire().await.ok()?;
            if !self.spend() {
                return None;
            }
            let url = url
                .replace("{z}", "14")
                .replace("{x}", &x.to_string())
                .replace("{y}", &y.to_string());
            let mut res = self.http.get(url).send().await.ok()?;
            match res.status().as_u16() {
                200 => {}
                204 | 404 | 410 => return Some((vec![], true)),
                _ => return None,
            }
            let mut b = vec![];
            while let Some(c) = res.chunk().await.ok()? {
                if b.len() + c.len() > MAX_TILE_BYTES {
                    return None;
                }
                b.extend_from_slice(&c);
            }
            Some((b, true))
        };
        task::timeout(UPSTREAM_TIMEOUT, get).await.ok()?
    }

    /// Takes one request from today's budget.
    fn spend(&self) -> bool {
        let day = self.now() / DAY;
        let mut s = self.spent.lock().unwrap_or_else(|e| e.into_inner());
        if day > s.0 {
            *s = (day, 0);
        }
        let left = s.1 < self.daily_max;
        s.1 += u32::from(left);
        left
    }

    /// The current build's `{z}/{x}/{y}` URL. It must sit under the TileJSON's own address, so nothing can steer
    /// requests elsewhere. When a refresh fails, the build known before keeps working.
    async fn build(&self) -> Option<String> {
        let mut b = self.build.lock().await;
        if b.0 > self.now() {
            return b.1.clone();
        }
        let ask = async {
            let res = self.http.get(&self.planet).send().await.ok()?;
            let v: serde_json::Value = res.error_for_status().ok()?.json().await.ok()?;
            let url = v["tiles"][0].as_str()?;
            let ours = url.starts_with(&format!("{}/", self.planet))
                && ["{z}", "{x}", "{y}"].iter().all(|p| url.contains(p));
            ours.then(|| url.to_string())
        };
        match ask.await {
            Some(url) => *b = (self.now().saturating_add(BUILD_TTL), Some(url)),
            None => {
                eprintln!("detail tiles: current tile build unavailable");
                b.0 = self.now().saturating_add(BUILD_RETRY);
            }
        }
        b.1.clone()
    }
}

/// version, z, x and file as the path gives them, if they name a tile made here.
fn parse_request(version: &str, z: &str, x: &str, file: &str) -> Option<(u8, u32, u32)> {
    let z = u8::try_from(digits(z, 2)?).ok()?;
    let (x, y) = (digits(x, 5)?, digits(file.strip_suffix(".pbf")?, 5)?);
    (version == VERSION && ZOOMS.contains(&z) && x < 1 << z && y < 1 << z).then_some((z, x, y))
}

/// `GET /tiles/detail/v1/{z}/{x}/{y}.pbf`. Public like the terrain tiles, and "not now" is the same quick 204.
pub async fn tile(
    State(detail): State<Arc<Detail>>,
    path: Result<Path<(String, String, String, String)>, PathRejection>,
) -> Response {
    let Ok(Path((version, z, x, file))) = path else {
        return not_found().await;
    };
    let Some((z, x, y)) = parse_request(&version, &z, &x, &file) else {
        return not_found().await;
    };
    let keep = |whole| {
        if whole {
            "public, max-age=604800"
        } else {
            RETRY_SOON
        }
    };
    match detail.tile(z, x, y).await {
        Some(m) => (
            [
                (header::CONTENT_TYPE, "application/x-protobuf"),
                (header::CACHE_CONTROL, keep(m.complete)),
            ],
            m.bytes,
        )
            .into_response(),
        None => (
            StatusCode::NO_CONTENT,
            [(header::CACHE_CONTROL, keep(false))],
        )
            .into_response(),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use axum::{Router, routing::get};
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    /// One line to put in a test tile: class, first point, then one step.
    pub(crate) struct Line(pub &'static str, pub (i64, i64), pub (i64, i64));

    /// A vector tile with `lines` in each named layer. Each line also carries a name the merge must drop.
    pub(crate) fn mvt(layers: &[(&str, &[Line])], extent: u64) -> Vec<u8> {
        let mut out = vec![];
        for (name, lines) in layers {
            let mut l = vec![];
            bytes(&mut l, 1, name.as_bytes());
            for (i, Line(_, a, d)) in lines.iter().enumerate() {
                let mut tags = vec![];
                for v in [0, i as u64, 1, i as u64] {
                    varint(&mut tags, v);
                }
                let mut geom = vec![];
                for v in [9, zigzag(a.0), zigzag(a.1), 10, zigzag(d.0), zigzag(d.1)] {
                    varint(&mut geom, v);
                }
                let mut f = vec![];
                bytes(&mut f, 2, &tags);
                number(&mut f, 3, 2);
                bytes(&mut f, 4, &geom);
                bytes(&mut l, 2, &f);
            }
            bytes(&mut l, 3, b"class");
            bytes(&mut l, 3, b"name");
            for Line(class, ..) in *lines {
                let mut v = vec![];
                bytes(&mut v, 1, class.as_bytes());
                bytes(&mut l, 4, &v);
            }
            number(&mut l, 5, extent);
            number(&mut l, 15, 2);
            bytes(&mut out, 3, &l);
        }
        out
    }

    /// (layer, extent, keys, [(class, geometry as signed numbers)]), decoded independently of `merge`.
    type Seen = (String, u64, Vec<String>, Vec<(String, Vec<i64>)>);
    pub(crate) fn read(tile: &[u8]) -> Vec<Seen> {
        let text = |b: &[u8]| String::from_utf8(b.to_vec()).unwrap();
        let layers = fields(tile).unwrap();
        layers
            .iter()
            .map(|(_, l)| {
                let f = fields(l.bytes()).unwrap();
                let all = |tag| f.iter().filter(move |(t, _)| *t == tag).map(|(_, v)| v);
                let keys: Vec<String> = all(3).map(|v| text(v.bytes())).collect();
                let vals: Vec<String> = all(4)
                    .map(|v| text(fields(v.bytes()).unwrap()[0].1.bytes()))
                    .collect();
                let feats = all(2)
                    .map(|v| {
                        let f = fields(v.bytes()).unwrap();
                        let nums = |tag| {
                            let b = f.iter().find(|(t, _)| *t == tag).unwrap().1.bytes();
                            let (mut i, mut out) = (0, vec![]);
                            while i < b.len() {
                                out.push(read_varint(b, &mut i).unwrap());
                            }
                            out
                        };
                        let tags = nums(2);
                        let class = tags
                            .chunks(2)
                            .find(|t| keys[t[0] as usize] == "class")
                            .map(|t| vals[t[1] as usize].clone())
                            .unwrap();
                        let g = nums(4);
                        let g = [1, 2, 4, 5].map(|i| unzigzag(g[i])).to_vec();
                        (class, g)
                    })
                    .collect();
                (
                    text(all(1).next().unwrap().bytes()),
                    all(5).next().unwrap().number(),
                    keys,
                    feats,
                )
            })
            .collect()
    }

    fn kid(lines: &[Line]) -> Option<Vec<u8>> {
        Some(mvt(&[("transportation", lines)], 4096))
    }

    #[test]
    fn keeps_only_outdoor_lines_and_the_properties_the_style_reads() {
        let t = mvt(
            &[
                (
                    "transportation",
                    &[
                        Line("track", (1, 2), (3, 4)),
                        Line("primary", (5, 5), (1, 1)),
                        Line("path", (7, 8), (1, 0)),
                    ],
                ),
                ("waterway", &[Line("stream", (9, 9), (1, 1))]),
                ("building", &[Line("track", (0, 0), (1, 1))]),
            ],
            4096,
        );
        let (out, whole) = merge(&[Some(t), Some(vec![]), Some(vec![]), Some(vec![])], 4096);
        assert!(whole);
        let seen = read(&out);
        let names: Vec<_> = seen.iter().map(|l| l.0.as_str()).collect();
        assert_eq!(names, ["transportation", "waterway"]);
        let classes: Vec<_> = seen[0].3.iter().map(|f| f.0.as_str()).collect();
        assert_eq!(classes, ["track", "path"]);
        assert!(seen.iter().all(|l| l.2 == ["class"]), "no names: {seen:?}");
    }

    #[test]
    fn each_child_lands_in_its_quarter_and_only_its_first_point_moves() {
        let one = |x| kid(&[Line("track", (x, -5), (30, -40))]);
        let (out, whole) = merge(&[one(1), one(2), one(3), one(4)], 4096);
        assert!(whole);
        let seen = read(&out);
        assert_eq!(seen[0].1, 8192, "extent doubles");
        let g: Vec<_> = seen[0].3.iter().map(|f| f.1.clone()).collect();
        assert_eq!(
            g,
            [
                [1, -5, 30, -40],
                [4098, -5, 30, -40],
                [3, 4091, 30, -40],
                [4100, 4091, 30, -40]
            ]
        );
    }

    #[test]
    fn a_broken_or_missing_child_costs_only_its_own_lines() {
        let good = || kid(&[Line("path", (1, 1), (2, 2))]);
        let mut cut = good().unwrap();
        cut.truncate(cut.len() - 3);
        let odd = Some(mvt(
            &[("transportation", &[Line("path", (1, 1), (2, 2))])],
            512,
        ));
        for bad in [None, Some(cut), Some(vec![0xFF; 64]), odd] {
            let (out, whole) = merge(&[good(), bad, good(), good()], 4096);
            assert!(!whole);
            assert_eq!(read(&out)[0].3.len(), 3);
        }
    }

    /// A stand-in for OpenFreeMap: counts z14 tiles; x = 9 and 11 fail while `down`, x = 8 is too big, x = 7 is missing.
    pub(crate) struct Fake {
        pub hits: AtomicUsize,
        pub down: AtomicBool,
    }
    pub(crate) async fn upstream(other_host: bool) -> (Arc<Fake>, String) {
        let fake = Arc::new(Fake {
            hits: AtomicUsize::new(0),
            down: AtomicBool::new(false),
        });
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", l.local_addr().unwrap());
        let tiles = if other_host {
            "https://example.com/planet/b1/{z}/{x}/{y}.pbf".to_string()
        } else {
            format!("{base}/planet/b1/{{z}}/{{x}}/{{y}}.pbf")
        };
        let f = fake.clone();
        let app = Router::new()
            .route(
                "/planet",
                get(move || async move { axum::Json(serde_json::json!({ "tiles": [tiles] })) }),
            )
            .route(
                "/planet/b1/{z}/{x}/{y}",
                get(move |Path((z, x, _)): Path<(u8, u32, String)>| async move {
                    assert_eq!(z, 14);
                    f.hits.fetch_add(1, Ordering::SeqCst);
                    if (x == 9 || x == 11) && f.down.load(Ordering::SeqCst) {
                        return StatusCode::BAD_GATEWAY.into_response();
                    }
                    match x {
                        7 => StatusCode::NOT_FOUND.into_response(),
                        8 => vec![0u8; MAX_TILE_BYTES + 1].into_response(),
                        _ => kid(&[Line("track", (1, 1), (2, 2))])
                            .unwrap()
                            .into_response(),
                    }
                }),
            );
        task::spawn(async move { axum::serve(l, app).await.unwrap() });
        (fake, format!("{base}/planet"))
    }

    pub(crate) fn detail(planet: String, dir: &str) -> Detail {
        let cache = TileCache::new(crate::tilecache::tests::tmp(dir), 1 << 30, 1e6, 1e6);
        Detail::new(
            crate::client(net::Client::builder().no_proxy()),
            planet,
            Arc::new(cache),
        )
    }

    fn tracks(m: &Made) -> usize {
        read(&m.bytes).iter().map(|l| l.3.len()).sum()
    }

    #[tokio::test]
    async fn z12_is_built_once_and_its_z13_tiles_are_then_free() {
        let (up, url) = upstream(false).await;
        let d = detail(url, "detail-once");
        let m = d.tile(12, 5, 5).await.unwrap();
        assert!(m.complete);
        assert_eq!(tracks(&m), 16);
        assert_eq!(read(&m.bytes)[0].1, 16384);
        assert_eq!(up.hits.load(Ordering::SeqCst), 16);
        assert_eq!(tracks(&d.tile(13, 11, 10).await.unwrap()), 4);
        assert_eq!(tracks(&d.tile(12, 5, 5).await.unwrap()), 16);
        assert_eq!(up.hits.load(Ordering::SeqCst), 16, "all from the cache");
    }

    #[tokio::test]
    async fn a_failed_tile_leaves_a_gap_that_is_not_kept() {
        let (up, url) = upstream(false).await;
        up.down.store(true, Ordering::SeqCst);
        let d = detail(url, "detail-gap");
        let m = d.tile(12, 2, 0).await.unwrap(); // z14 x 8..11: 8 is too big, 9 is down
        assert!(!m.complete);
        assert_eq!(tracks(&m), 4);
        let before = up.hits.load(Ordering::SeqCst);
        d.tile(12, 2, 0).await.unwrap();
        assert!(up.hits.load(Ordering::SeqCst) > before, "asked again");
        // A tile the upstream says it doesn't have is empty, not a failure.
        let m = d.tile(13, 3, 0).await.unwrap(); // z14 x 6..7
        assert!(m.complete);
        assert_eq!(tracks(&m), 2);
    }

    #[tokio::test]
    async fn an_expired_tile_is_served_while_the_upstream_is_down() {
        let (up, url) = upstream(false).await;
        let mut d = detail(url, "detail-stale");
        d.tile(13, 5, 0).await.unwrap(); // z14 x 10..11
        d.clock = |_| u64::MAX / 2;
        assert_eq!(tracks(&d.tile(13, 5, 0).await.unwrap()), 4);
        assert_eq!(up.hits.load(Ordering::SeqCst), 8, "expired: asked again");
        up.down.store(true, Ordering::SeqCst);
        d.clock = |_| u64::MAX - 1;
        let m = d.tile(13, 5, 0).await.unwrap();
        assert!(!m.complete, "so the map asks again soon");
        assert_eq!(tracks(&m), 4);
    }

    #[tokio::test]
    async fn refuses_a_tilejson_that_points_elsewhere_and_a_spent_budget() {
        let (up, url) = upstream(true).await;
        assert!(
            detail(url, "detail-elsewhere")
                .tile(13, 5, 0)
                .await
                .is_none()
        );
        assert_eq!(up.hits.load(Ordering::SeqCst), 0);
        let (up, url) = upstream(false).await;
        let mut d = detail(url, "detail-budget");
        d.daily_max = 2;
        assert!(!d.tile(13, 5, 0).await.unwrap().complete);
        assert_eq!(up.hits.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn serves_only_its_version_zooms_and_grid() {
        let p = |v, z, x, f| parse_request(v, z, x, f);
        assert_eq!(p("v1", "12", "2421", "1623.pbf"), Some((12, 2421, 1623)));
        assert_eq!(p("v1", "13", "0", "8191.pbf"), Some((13, 0, 8191)));
        for (v, z, x, f) in [
            ("v0", "12", "1", "1.pbf"),
            ("v1", "11", "1", "1.pbf"),
            ("v1", "14", "1", "1.pbf"),
            ("v1", "12", "4096", "1.pbf"),
            ("v1", "12", "01", "1.pbf"),
            ("v1", "12", "-1", "1.pbf"),
            ("v1", "12", "1", "1.png"),
            ("v1", "12", "1", "1"),
        ] {
            assert_eq!(p(v, z, x, f), None, "{v}/{z}/{x}/{f}");
        }
    }
}
