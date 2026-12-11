//! Paraphrase's fake world, made in code from one seed: people, posts and their threads, trends, notifications,
//! messages, money and spaces. No network, no accounts, no real people or brands. Same seed, same world on every
//! target.
//!
//! The content is tables (`USERS`, `POSTS`, `REPLIES`, …); `Store::new` deals them out with a small PRNG. To add
//! content: a row. A screen's own canned content (Prism's answers, a settings list) lives in its screen file; data
//! more than one screen reads goes here, each lane's additions in its own section at the end of `Store`.

use std::sync::Arc;
use std::time::Duration;

use parallax::gpui::Image;

use crate::art::{self, Art, Encoding, Motion, MotionKind, PHOTO_STYLES, Pic, Picture, Style};

pub type UserId = usize;
pub type PostId = usize;
pub type ChatId = usize;
pub type SpaceId = usize;

/// xorshift64*: small, fast, the same everywhere.
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed.wrapping_mul(0x2545_F491_4F6C_DD1D) | 1)
    }

    pub fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// 0..n (0 for n = 0).
    pub fn below(&mut self, n: usize) -> usize {
        match n {
            0 => 0,
            n => (self.next() % n as u64) as usize,
        }
    }

    /// lo..hi.
    pub fn range(&mut self, lo: f32, hi: f32) -> f32 {
        let unit = (self.next() >> 40) as f32 / (1u64 << 24) as f32;
        lo + (hi - lo) * unit
    }

    pub fn chance(&mut self, p: f32) -> bool {
        self.range(0., 1.) < p
    }

    /// A count spread over orders of magnitude: 10^lo..10^hi.
    pub fn magnitude(&mut self, lo: f32, hi: f32) -> u32 {
        10f32.powf(self.range(lo, hi)) as u32
    }
}

/// The check beside a name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Badge {
    None,
    /// A Paraphrase Pro person (the accent check).
    Accent,
    /// An organisation (gold).
    Gold,
    /// An institution (grey).
    Grey,
}

#[derive(Clone)]
pub struct User {
    pub id: UserId,
    pub name: &'static str,
    pub handle: &'static str,
    pub bio: &'static str,
    pub location: &'static str,
    pub website: &'static str,
    pub joined: &'static str,
    pub followers: u32,
    pub following: u32,
    pub badge: Badge,
    pub avatar: Picture,
    pub banner: Picture,
    pub follows_you: bool,
}

/// One item of a post's media grid.
#[derive(Clone)]
pub enum Media {
    /// A photo: AVIF renditions, a WebP fallback (src/art.rs).
    Image(Picture),
    /// An HDR photo, served as `Encoding::AvifPq` or `Encoding::UltraHdr` (its highlights pass SDR white).
    Hdr(Picture, Encoding),
    /// The native video player in a cutout (src/video/), its poster until it plays.
    Video(Clip),
    /// A looping generated animation, muted autoplay.
    Motion(Motion),
}

/// A video post's clip: every clip plays the owner's Parallax video, whose ladder is assets/video/ (src/video/).
#[derive(Clone)]
pub struct Clip {
    /// The post it belongs to: tapping the player opens its media viewer.
    pub post: PostId,
    /// The poster frame (assets/video/poster.avif): under the player until it plays, and a quote's thumbnail.
    pub poster: Picture,
    pub seconds: u32,
    /// A live stream: a LIVE badge where the remaining time would be.
    pub live: bool,
    /// One for the whole store: which clip plays.
    pub stage: crate::video::Stage,
}

#[derive(Clone)]
pub struct Poll {
    pub options: Vec<(&'static str, u32)>,
    /// "6 hours left", "Final results".
    pub status: &'static str,
}

#[derive(Clone)]
pub struct LinkCard {
    pub domain: &'static str,
    pub title: &'static str,
    pub art: Art,
}

#[derive(Clone)]
pub struct Counts {
    pub replies: u32,
    pub reposts: u32,
    pub likes: u32,
    pub views: u32,
    pub bookmarks: u32,
}

#[derive(Clone)]
pub struct Post {
    pub id: PostId,
    pub author: UserId,
    pub text: &'static str,
    /// Minutes ago.
    pub minutes: u32,
    pub counts: Counts,
    pub media: Vec<Media>,
    pub quote: Option<PostId>,
    pub poll: Option<Poll>,
    pub link: Option<LinkCard>,
    pub reply_to: Option<PostId>,
    /// Replies, oldest first.
    pub replies: Vec<PostId>,
}

#[derive(Clone)]
pub struct Trend {
    pub category: &'static str,
    pub topic: &'static str,
    pub posts: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotificationKind {
    Like(PostId),
    Repost(PostId),
    Reply(PostId),
    Mention(PostId),
    Follow,
}

#[derive(Clone)]
pub struct Notification {
    pub kind: NotificationKind,
    pub actors: Vec<UserId>,
    pub minutes: u32,
}

#[derive(Clone)]
pub struct Message {
    pub mine: bool,
    pub text: &'static str,
    pub minutes: u32,
}

#[derive(Clone)]
pub struct Chat {
    pub id: ChatId,
    pub with: UserId,
    pub messages: Vec<Message>,
    pub unread: bool,
}

/// Who money went to or came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Party {
    Person(UserId),
    Merchant {
        name: &'static str,
        kind: &'static str,
    },
}

#[derive(Clone)]
pub struct Activity {
    pub party: Party,
    pub memo: &'static str,
    /// Positive: money in.
    pub cents: i64,
    pub when: &'static str,
}

#[derive(Clone)]
pub struct Space {
    pub id: SpaceId,
    pub title: &'static str,
    pub topic: &'static str,
    pub host: UserId,
    pub speakers: Vec<UserId>,
    pub listeners: u32,
    pub live: bool,
}

/// The world: built once at start, read by every screen through the app state.
#[derive(Clone)]
pub struct Store {
    pub me: UserId,
    pub users: Vec<User>,
    pub posts: Vec<Post>,
    /// Top-level posts for "For you", newest first.
    pub for_you: Vec<PostId>,
    /// Top-level posts by people the viewer follows, newest first.
    pub following: Vec<PostId>,
    pub trends: Vec<Trend>,
    pub notifications: Vec<Notification>,
    pub chats: Vec<Chat>,
    pub activity: Vec<Activity>,
    pub balance_cents: i64,
    pub spaces: Vec<Space>,
    /// The Parallax mark, as provided.
    pub mark: Arc<Image>,
    // Lane sections: add a block below with a `// <lane>:` comment, and its line in `Store::new`.
    // social:
    pub social: Social,
}

impl Store {
    pub fn new() -> Self {
        let mut rng = Rng::new(0x9A2A_9C1A);
        let users: Vec<User> = USERS
            .iter()
            .enumerate()
            .map(|(id, row)| User {
                id,
                name: row.0,
                handle: row.1,
                bio: row.2,
                location: row.3,
                website: row.4,
                badge: row.5,
                joined: JOINED[rng.below(JOINED.len())],
                followers: rng.magnitude(2., 6.3),
                following: rng.magnitude(1.5, 3.3),
                avatar: Picture::avatar(id),
                banner: Picture::banner(id),
                follows_you: rng.chance(0.3),
            })
            .collect();
        let me = 0;
        let mut posts: Vec<Post> = Vec::new();
        let stage = crate::video::Stage::default();
        let mut minutes = 2;
        for (row, (text, extra)) in POSTS.iter().enumerate() {
            minutes += 3 + rng.below(40) as u32 + (row as u32 / 10) * 20;
            let author = 1 + rng.below(users.len() - 1);
            let views = rng.magnitude(2.5, 6.6);
            let likes = (views as f32 * rng.range(0.004, 0.06)) as u32;
            let id = posts.len();
            let mut post = Post {
                id,
                author,
                text,
                minutes,
                counts: Counts {
                    replies: (likes as f32 * rng.range(0.02, 0.15)) as u32,
                    reposts: (likes as f32 * rng.range(0.05, 0.3)) as u32,
                    likes,
                    views,
                    bookmarks: (likes as f32 * rng.range(0.01, 0.2)) as u32,
                },
                media: Vec::new(),
                quote: None,
                poll: None,
                link: None,
                reply_to: None,
                replies: Vec::new(),
            };
            let seed = id as u64 * 31 + 7;
            match extra {
                Extra::None => {}
                Extra::Photos(pics) => {
                    post.media = pics
                        .iter()
                        .map(|pic| Media::Image(Picture::of(*pic)))
                        .collect();
                }
                Extra::Hdr(pic, encoding) => {
                    post.media = vec![Media::Hdr(Picture::of(*pic), *encoding)]
                }
                Extra::Video => {
                    post.media = vec![Media::Video(Clip {
                        post: id,
                        poster: crate::video::poster(),
                        seconds: 60,
                        // The newest video post is still streaming.
                        live: minutes < 60,
                        stage: stage.clone(),
                    })]
                }
                Extra::Motion(kind) => {
                    post.media = vec![Media::Motion(Motion {
                        kind: *kind,
                        palette: art::PALETTES[rng.below(art::PALETTES.len())],
                        period: Duration::from_millis(2400 + rng.below(3) as u64 * 800),
                    })]
                }
                Extra::Poll(options, status) => {
                    post.poll = Some(Poll {
                        options: options
                            .iter()
                            .map(|o| (*o, rng.magnitude(1., 3.8)))
                            .collect(),
                        status,
                    })
                }
                Extra::Link(domain, title) => {
                    post.link = Some(LinkCard {
                        domain,
                        title,
                        art: Art::new(PHOTO_STYLES[rng.below(PHOTO_STYLES.len())], seed, 1.91),
                    })
                }
                Extra::Quote => post.quote = id.checked_sub(1 + rng.below(id.min(12))),
            }
            posts.push(post);
        }
        let top_level = posts.len();
        // Threads: a few replies under most posts, by other people, minutes after the post.
        for parent in 0..top_level {
            for _ in 0..rng.below(6) {
                let id = posts.len();
                let parent_minutes = posts[parent].minutes;
                let likes = rng.magnitude(0., 3.);
                posts.push(Post {
                    id,
                    author: 1 + rng.below(users.len() - 1),
                    text: REPLIES[rng.below(REPLIES.len())],
                    minutes: parent_minutes.saturating_sub(1 + rng.below(50) as u32),
                    counts: Counts {
                        replies: rng.below(12) as u32,
                        reposts: likes / 12,
                        likes,
                        views: likes * 40 + 120,
                        bookmarks: likes / 30,
                    },
                    media: Vec::new(),
                    quote: None,
                    poll: None,
                    link: None,
                    reply_to: Some(parent),
                    replies: Vec::new(),
                });
                posts[parent].replies.push(id);
            }
        }
        // My own posts, so the profile, notifications and money have something of mine.
        for post in posts.iter_mut().take(top_level).skip(4).step_by(9) {
            post.author = me;
        }
        let for_you: Vec<PostId> = (0..top_level).collect();
        let followed: Vec<bool> = (0..users.len()).map(|_| rng.chance(0.45)).collect();
        let following = for_you
            .iter()
            .copied()
            .filter(|id| followed[posts[*id].author])
            .collect();
        let mine: Vec<PostId> = (0..top_level)
            .filter(|id| posts[*id].author == me)
            .collect();
        let notifications = (0..40)
            .map(|i| {
                let post = mine[i % mine.len().max(1)];
                let kind = match i % 5 {
                    0 | 3 => NotificationKind::Like(post),
                    1 => NotificationKind::Repost(post),
                    2 => NotificationKind::Follow,
                    _ => match rng.chance(0.5) {
                        true => NotificationKind::Reply(post),
                        false => NotificationKind::Mention(post),
                    },
                };
                let actors = (0..1 + rng.below(5))
                    .map(|_| 1 + rng.below(users.len() - 1))
                    .collect();
                Notification {
                    kind,
                    actors,
                    minutes: (i as u32 + 1) * (9 + rng.below(50) as u32),
                }
            })
            .collect();
        let chats = CHATS
            .iter()
            .enumerate()
            .map(|(id, (with, lines))| {
                let mut minutes = (id as u32 + 1) * 37 + lines.len() as u32 * 3;
                Chat {
                    id,
                    with: *with,
                    unread: id < 3,
                    messages: lines
                        .iter()
                        .map(|(mine, text)| {
                            minutes = minutes.saturating_sub(1 + rng.below(4) as u32);
                            Message {
                                mine: *mine,
                                text,
                                minutes,
                            }
                        })
                        .collect(),
                }
            })
            .collect();
        let activity: Vec<Activity> = ACTIVITY
            .iter()
            .map(|(party, memo, cents, when)| Activity {
                party: *party,
                memo,
                cents: *cents,
                when,
            })
            .collect();
        let spaces = SPACES
            .iter()
            .enumerate()
            .map(|(id, (title, topic, live))| Space {
                id,
                title,
                topic,
                host: 1 + rng.below(users.len() - 1),
                speakers: (0..2 + rng.below(4))
                    .map(|_| 1 + rng.below(users.len() - 1))
                    .collect(),
                listeners: rng.magnitude(1.5, 4.6),
                live: *live,
            })
            .collect();
        Store {
            me,
            users,
            for_you,
            following,
            trends: TRENDS
                .iter()
                .map(|(category, topic, posts)| Trend {
                    category,
                    topic,
                    posts: *posts,
                })
                .collect(),
            notifications,
            chats,
            balance_cents: 2_575_221,
            activity,
            spaces,
            mark: art::mark(),
            social: Social::new(),
            posts,
        }
    }

    pub fn user(&self, id: UserId) -> &User {
        &self.users[id.min(self.users.len() - 1)]
    }

    pub fn post(&self, id: PostId) -> &Post {
        &self.posts[id.min(self.posts.len() - 1)]
    }

    /// People to follow: everyone the viewer doesn't, by followers.
    pub fn who_to_follow(&self, count: usize) -> Vec<UserId> {
        let mut ids: Vec<UserId> = (1..self.users.len()).collect();
        ids.sort_by_key(|id| std::cmp::Reverse(self.users[*id].followers));
        ids.into_iter().skip(3).step_by(4).take(count).collect()
    }
}

/// "3m", "5h", "Dec 2": X's short age of a post.
pub fn ago(minutes: u32) -> String {
    match minutes {
        0..60 => format!("{}m", minutes.max(1)),
        60..1440 => format!("{}h", minutes / 60),
        _ => format!("Dec {}", (11u32).saturating_sub(minutes / 1440).max(1)),
    }
}

/// "", "842", "4.2K", "12K", "3.1M": X's short counts (empty for none).
pub fn count(n: u32) -> String {
    let short = |n: f32, unit: &str| match n < 10. {
        true => format!("{:.1}{unit}", n).replace(".0", ""),
        false => format!("{:.0}{unit}", n),
    };
    match n {
        0 => String::new(),
        1..1000 => n.to_string(),
        1000..1_000_000 => short(n as f32 / 1000., "K"),
        _ => short(n as f32 / 1_000_000., "M"),
    }
}

/// "$25,752.21": cents as money.
pub fn money(cents: i64) -> String {
    let (sign, cents) = (if cents < 0 { "-" } else { "" }, cents.unsigned_abs());
    let dollars = (cents / 100).to_string();
    let mut grouped = String::new();
    for (i, digit) in dollars.chars().enumerate() {
        if i > 0 && (dollars.len() - i) % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    format!("{sign}${grouped}.{:02}", cents % 100)
}

/// What a post row carries besides text.
enum Extra {
    None,
    /// The photos, in grid order.
    Photos(&'static [Pic]),
    /// An HDR photo and the encoding the post serves it in.
    Hdr(Pic, Encoding),
    Video,
    Motion(MotionKind),
    Poll(&'static [&'static str], &'static str),
    Link(&'static str, &'static str),
    /// Quotes an earlier post.
    Quote,
}

const JOINED: [&str; 8] = [
    "March 2013",
    "June 2015",
    "January 2017",
    "September 2018",
    "April 2020",
    "November 2021",
    "July 2023",
    "February 2025",
];

/// (name, handle, bio, location, website, badge). Row 0 is the viewer. Everyone is made up.
const USERS: [(&str, &str, &str, &str, &str, Badge); 40] = [
    (
        "Robin Vale",
        "robinvale",
        "Building Paraphrase on Parallax. One codebase, six screens, zero sleep.",
        "Lisbon",
        "robinvale.dev",
        Badge::Accent,
    ),
    (
        "Mara Lindqvist",
        "maralind",
        "Rust at work, sourdough at home. Opinions are my cat's.",
        "Stockholm",
        "mara.codes",
        Badge::Accent,
    ),
    (
        "Theo Nakamura",
        "theo_ships",
        "Mobile dev. I make buttons feel nice. Haptics enjoyer.",
        "Osaka",
        "theo.dev",
        Badge::Accent,
    ),
    (
        "Priya Raman",
        "priyabuilds",
        "Design systems & type nerd. Kerning is a love language.",
        "Bengaluru",
        "priya.design",
        Badge::Accent,
    ),
    (
        "Oskar Brandt",
        "oskarb",
        "Compilers, coffee, cycling. In that order.",
        "Berlin",
        "oskar.blog",
        Badge::None,
    ),
    (
        "Lena Okoye",
        "lenaokoye",
        "Founder @Driftwood (we make tide clocks for devs). Ex-infra.",
        "Lagos",
        "driftwood.example",
        Badge::Accent,
    ),
    (
        "Sam Whitfield",
        "samw",
        "Writing a GPU renderer for fun. Send help or shaders.",
        "Leeds",
        "",
        Badge::None,
    ),
    (
        "Ines Carvalho",
        "inescarvalho",
        "Product @Kettle. Shipping small things often.",
        "Porto",
        "kettle.example",
        Badge::Accent,
    ),
    (
        "Kettle",
        "kettleapp",
        "The calm to-do list. Brewed slowly, shipped weekly.",
        "Everywhere",
        "kettle.example",
        Badge::Gold,
    ),
    (
        "Dev Weekly",
        "devweekly",
        "The week in code, in five minutes. Every Friday.",
        "Internet",
        "devweekly.example",
        Badge::Gold,
    ),
    (
        "Jonah Feld",
        "jonahfeld",
        "Accessibility advocate. Screen readers are users too.",
        "Toronto",
        "jonah.fyi",
        Badge::Accent,
    ),
    (
        "Aiko Mori",
        "aikomori",
        "Illustrator. Mostly cats, sometimes trains.",
        "Kyoto",
        "aiko.art",
        Badge::None,
    ),
    (
        "Rafael Duarte",
        "rafa_dev",
        "Backend person learning frontend. Pray for me.",
        "São Paulo",
        "",
        Badge::None,
    ),
    (
        "Grace Mbeki",
        "gracembeki",
        "Staff engineer. I delete code for a living.",
        "Cape Town",
        "grace.engineering",
        Badge::Accent,
    ),
    (
        "Night Owl Coffee",
        "nightowlbeans",
        "Roasters for people who deploy on Fridays.",
        "Portland",
        "nightowl.example",
        Badge::Gold,
    ),
    (
        "Felix Hartmann",
        "felixh",
        "Motion designer. Everything should spring.",
        "Vienna",
        "felix.motion",
        Badge::None,
    ),
    (
        "Zoe Laurent",
        "zoelaurent",
        "Startup advisor, recovering founder, part-time potter.",
        "Paris",
        "zoe.example",
        Badge::Accent,
    ),
    (
        "Open Pixel Society",
        "openpixels",
        "A non-profit for open design tools.",
        "Remote",
        "openpixels.example",
        Badge::Grey,
    ),
    (
        "Marcus Reid",
        "marcusreid",
        "SRE. My pager and I are in a committed relationship.",
        "Dublin",
        "",
        Badge::None,
    ),
    (
        "Hana Kowalski",
        "hanak",
        "Flutter → Rust convert. Writing about the journey.",
        "Kraków",
        "hana.blog",
        Badge::Accent,
    ),
    (
        "Benji Cole",
        "benjicole",
        "I review PRs at 2am so you don't have to.",
        "Austin",
        "",
        Badge::None,
    ),
    (
        "Yara Haddad",
        "yarahaddad",
        "iOS engineer. Dynamic Type or bust.",
        "Beirut",
        "yara.dev",
        Badge::Accent,
    ),
    (
        "The Byte Bakery",
        "bytebakery",
        "Fresh tutorials, baked daily.",
        "Internet",
        "bytebakery.example",
        Badge::Gold,
    ),
    (
        "Nils Eriksen",
        "nils_e",
        "Game dev. Currently fighting a physics engine.",
        "Oslo",
        "nils.games",
        Badge::None,
    ),
    (
        "Chloe Tan",
        "chloetan",
        "Android dev. Predictive back is my personality now.",
        "Singapore",
        "chloe.dev",
        Badge::Accent,
    ),
    (
        "Pebble Labs",
        "pebblelabs",
        "Tiny tools for big teams.",
        "Amsterdam",
        "pebble.example",
        Badge::Gold,
    ),
    (
        "Omar Siddiqui",
        "omarsid",
        "Data viz. Every chart is a story.",
        "Karachi",
        "omar.charts",
        Badge::None,
    ),
    (
        "Luca Moretti",
        "lucamoretti",
        "Web perf. Your bundle is too big (lovingly).",
        "Milan",
        "luca.perf",
        Badge::Accent,
    ),
    (
        "Ada Fernsby",
        "adafern",
        "PhD in type systems, MSc in naps.",
        "Edinburgh",
        "",
        Badge::None,
    ),
    (
        "Kofi Mensah",
        "kofimensah",
        "Building fintech for the next billion. Also: jollof.",
        "Accra",
        "kofi.example",
        Badge::Accent,
    ),
    (
        "Saoirse Byrne",
        "saoirseb",
        "Tech writer. Docs are a product.",
        "Galway",
        "saoirse.docs",
        Badge::None,
    ),
    (
        "Ravi Menon",
        "ravim",
        "Embedded Rust. Blinking LEDs professionally.",
        "Pune",
        "",
        Badge::None,
    ),
    (
        "Elena Petrova",
        "elenap",
        "Security researcher. Please rotate your keys.",
        "Sofia",
        "elena.sec",
        Badge::Accent,
    ),
    (
        "Tide Weather",
        "tideweather",
        "Forecasts with feelings.",
        "Coastal",
        "tide.example",
        Badge::Grey,
    ),
    (
        "Mateo Rojas",
        "mateorojas",
        "Indie hacker. 12 side projects, 1 user (me).",
        "Bogotá",
        "mateo.lol",
        Badge::None,
    ),
    (
        "Nora Fischer",
        "norafischer",
        "UX researcher. I watch people tap the wrong thing.",
        "Zurich",
        "nora.ux",
        Badge::Accent,
    ),
    (
        "Pixel the Cat",
        "pixelthecat",
        "Professional keyboard warmer. Mrrp.",
        "Your desk",
        "",
        Badge::None,
    ),
    (
        "Wen Li",
        "wenli",
        "Shader artist. Light is just math that glows.",
        "Shanghai",
        "wen.gl",
        Badge::Accent,
    ),
    (
        "Hugo Laine",
        "hugolaine",
        "CTO at a startup you haven't heard of yet.",
        "Helsinki",
        "",
        Badge::None,
    ),
    (
        "Amara Diallo",
        "amaradiallo",
        "Climate tech engineer. Optimist by policy.",
        "Dakar",
        "amara.earth",
        Badge::Accent,
    ),
];

/// The feed's top-level posts: (text, what it carries). Newest first.
const POSTS: [(&str, Extra); 88] = [
    (
        "Shipped the same app to iOS, Android, the web and three desktops today. Same Rust. Same pixels. Somebody pinch me. #parallax",
        Extra::Video,
    ),
    (
        "Sunset from the roof tonight. My phone can finally show what my eyes saw. #HDR",
        Extra::Hdr(Pic::HdrSunset, Encoding::UltraHdr),
    ),
    (
        "hot take: every button should have a spring. not a curve. a spring.",
        Extra::None,
    ),
    (
        "Which do you reach for first on a new project?",
        Extra::Poll(&["Rust", "TypeScript", "Swift", "A nap"], "6 hours left"),
    ),
    (
        "Our new onboarding is three screens shorter and conversion went up 18%. Less is more, again.",
        Extra::Photos(&[Pic::AppScreens]),
    ),
    (
        "Weekend hike photo dump",
        Extra::Photos(&[
            Pic::TrailDawn,
            Pic::AlpineLake,
            Pic::RidgeLine,
            Pic::SummitDusk,
        ]),
    ),
    (
        "PSA: your app is not slow, your images are 4000px wide. @lucamoretti told me to say this.",
        Extra::None,
    ),
    (
        "New post: how we made pull to refresh feel native on every platform without writing it six times.",
        Extra::Link(
            "bytebakery.example",
            "Pull to refresh, once: one state machine, six platforms",
        ),
    ),
    (
        "The cat has learned to press Enter. Two PRs merged this morning that I did not write.",
        Extra::Photos(&[Pic::CatKeys, Pic::CatWindow]),
    ),
    (
        "Neon test pattern for the new HDR pipeline. Look at the tubes on an HDR screen and tell me that's not magic.",
        Extra::Hdr(Pic::HdrNeon, Encoding::AvifPq),
    ),
    (
        "Motion study: three bars, one rule. Things strike on and off, never fade.",
        Extra::Motion(MotionKind::Strike),
    ),
    (
        "Reminder that accessibility is not a feature, it's the floor. Label your buttons.",
        Extra::Quote,
    ),
    (
        "Just deleted 4,000 lines of code and everything still works. Best day of the quarter.",
        Extra::None,
    ),
    (
        "coffee count: 3. bugs fixed: 1. bugs created: 2. we are net negative but caffeinated",
        Extra::None,
    ),
    (
        "Tabs or spaces? Wrong answers only.",
        Extra::Poll(
            &["Tabs", "Spaces", "Both, alternating", "I use a formatter"],
            "Final results",
        ),
    ),
    (
        "If your loading spinner spins for more than 2 seconds, show a skeleton. Your users will thank you.",
        Extra::Photos(&[Pic::SkeletonRows]),
    ),
    (
        "Our office plants are thriving since we moved them next to the build server. Warmth.",
        Extra::Photos(&[Pic::Monstera, Pic::PlantShelf, Pic::LeafMesh]),
    ),
    (
        "I asked Prism to explain lifetimes like I'm five. It drew me a picture of two balloons and a string. It worked.",
        Extra::None,
    ),
    (
        "Some days you write code. Some days you rename variables for six hours. Both are engineering.",
        Extra::None,
    ),
    (
        "Our tide clock now ships with a dark mode. The tides were already dark mode.",
        Extra::Link("driftwood.example", "Driftwood 2.0: tides, in the dark"),
    ),
    (
        "Generative loop for the conference intro. 40 lines of code, zero keyframes.",
        Extra::Motion(MotionKind::Orbit),
    ),
    (
        "Designers: what's the one token you wish every system had?",
        Extra::None,
    ),
    (
        "We open-sourced our icon set. 2,200 icons, all outlines, all yours.",
        Extra::Link(
            "openpixels.example",
            "Open Pixel icons are now free for everyone",
        ),
    ),
    (
        "A good error message is a tiny act of kindness.",
        Extra::Quote,
    ),
    (
        "The predictive back gesture on Android is so good I keep swiping back on my laptop.",
        Extra::None,
    ),
    (
        "Rewrote the gesture recognizer from scratch. Then found the old one was right. Reverted. Learned things.",
        Extra::None,
    ),
    (
        "Breaking: local developer discovers the bug was a missing semicolon in a YAML file that doesn't use semicolons.",
        Extra::None,
    ),
    (
        "Dawn over the harbour, 6:02am. Worth the alarm.",
        Extra::Photos(&[Pic::HarbourDawn]),
    ),
    (
        "Our team's velocity chart looks like a mountain range. Accurate, honestly.",
        Extra::Photos(&[Pic::VelocityChart]),
    ),
    (
        "The glowing mark, rendered in linear light. Brightness 5.0 on the near bar.",
        Extra::Hdr(Pic::HdrMark, Encoding::UltraHdr),
    ),
    (
        "Started journaling my debugging sessions. Day 1: it was DNS. Day 2: it was DNS.",
        Extra::None,
    ),
    (
        "What should we build next?",
        Extra::Poll(
            &["Offline mode", "Widgets", "A watch app", "Fewer meetings"],
            "2 days left",
        ),
    ),
    (
        "Friendly reminder that `cargo fmt` is free therapy.",
        Extra::None,
    ),
    (
        "Pair programming with someone who uses a different keyboard layout is a trust exercise.",
        Extra::None,
    ),
    (
        "Moodboard for the spring release. Lots of warm grain, soft shapes, one loud orange.",
        Extra::Photos(&[
            Pic::MoodGrain,
            Pic::MoodShapes,
            Pic::MoodMesh,
            Pic::MoodMark,
        ]),
    ),
    (
        "Live audio meter prototype. The bars are fake, the joy is real.",
        Extra::Motion(MotionKind::Equalizer),
    ),
    (
        "Hiring! We need someone who loves both Rust and type. Remote OK.",
        Extra::Link("pebble.example", "Pebble Labs is hiring a design engineer"),
    ),
    (
        "Every app should have a debug overlay that paints the padding. Changed my life.",
        Extra::Photos(&[Pic::DebugOverlay]),
    ),
    (
        "Spent the morning making a tooltip appear 50ms faster. Nobody will notice. I noticed.",
        Extra::None,
    ),
    (
        "Our release notes now include a 'things we broke on purpose' section. Honesty is a feature.",
        Extra::Quote,
    ),
    (
        "Trying a new pour-over recipe: 15g beans, 250g water, 3 minutes of staring into the void.",
        Extra::Photos(&[Pic::CoffeeTop, Pic::CoffeeBeans]),
    ),
    (
        "Building in public, day 112: the app has users. Plural. Two. Hi mom.",
        Extra::None,
    ),
    (
        "Night shift view from the office. The city never compiles.",
        Extra::Photos(&[Pic::NeonStreet]),
    ),
    (
        "If a UI has a 'Are you sure?' dialog, it probably needs an undo instead.",
        Extra::None,
    ),
    (
        "Our CI is green. I'm taking a screenshot for the family album.",
        Extra::Photos(&[Pic::CiGreen]),
    ),
    (
        "Thread: 10 things I learned shipping a cross-platform app",
        Extra::None,
    ),
    (
        "We made the like button pop. Then we made it pop less. Then a bit more. Design is iteration.",
        Extra::None,
    ),
    (
        "Weekend project: a synth that plays your git log. Merges are chords.",
        Extra::Video,
    ),
    (
        "The best performance optimisation is not doing the thing.",
        Extra::None,
    ),
    (
        "New tutorial: animated counters that don't jitter (tabular numerals!).",
        Extra::Link("bytebakery.example", "Counting up without the wobble"),
    ),
    (
        "My bug tracker has more emotional range than most novels.",
        Extra::None,
    ),
    (
        "Rainy day in the studio. Painting gradients by hand like it's 1998.",
        Extra::Photos(&[Pic::RainGlass, Pic::GradientDusk, Pic::GradientSea]),
    ),
    (
        "Hot take: dark mode should be the default for code and nothing else.",
        Extra::Poll(
            &["Agree", "Disagree", "Light mode supremacy"],
            "Final results",
        ),
    ),
    (
        "Shipped haptics on the pull to refresh. It goes 'thunk'. I've pulled it 400 times.",
        Extra::None,
    ),
    (
        "Our status page is now 100% green, which is how we know it's broken.",
        Extra::Quote,
    ),
    (
        "Fresh beans just landed: Midnight Merge, a dark roast for late deploys.",
        Extra::Photos(&[Pic::BeanBag]),
    ),
    (
        "The mountains don't care about your sprint goals and that's why I go there.",
        Extra::Photos(&[Pic::SummitDusk, Pic::RidgeLine]),
    ),
    (
        "Accessibility audit done. 3 bugs found, 3 fixed, 1 screen reader user very happy.",
        Extra::None,
    ),
    (
        "Our designer sent a 1px change with a 2,000 word rationale. It was right.",
        Extra::None,
    ),
    (
        "Space tonight 8pm: building native-feeling apps without six codebases. Come hang.",
        Extra::None,
    ),
    (
        "Is it a bug or a feature? Depends who's asking and how much they're paying.",
        Extra::None,
    ),
    (
        "Desk setup refresh. Yes the cat is part of the setup.",
        Extra::Photos(&[Pic::DeskCat]),
    ),
    (
        "Unpopular opinion: README files are the most important code you'll write.",
        Extra::Quote,
    ),
    (
        "Just found a comment from 2019 that says 'temporary fix'. It's load-bearing now.",
        Extra::None,
    ),
    (
        "Forecast for the week: 70% chance of merge conflicts, clearing by Friday.",
        Extra::Link("tide.example", "The developer weather report"),
    ),
    (
        "Shader of the day: a sea of soft orbs, all in one pass.",
        Extra::Photos(&[Pic::OrbSea]),
    ),
    (
        "The fastest way to learn a codebase is to break it in a branch.",
        Extra::None,
    ),
    (
        "We hit 1M downloads! Thank you for brewing slowly with us.",
        Extra::Photos(&[Pic::Confetti]),
    ),
    (
        "What's your favourite easing curve and why is it a spring?",
        Extra::None,
    ),
    (
        "Sketching UI on paper before Figma. My pens have opinions.",
        Extra::Photos(&[Pic::PaperSketch, Pic::OrbitStudy]),
    ),
    (
        "Release day. Changelog is longer than the code diff. As it should be.",
        Extra::None,
    ),
    (
        "Started a book club for technical books. First pick: a 900-page manual on fonts.",
        Extra::None,
    ),
    (
        "Seen at the meetup: someone running the same app on a phone, a tablet, a browser and a fridge.",
        Extra::Video,
    ),
    (
        "Typography tip: line height for body text around 1.3 to 1.5. Your eyes will thank you.",
        Extra::None,
    ),
    (
        "The intern found a race condition in 10 minutes that we missed for 2 years. Promote the intern.",
        Extra::None,
    ),
    (
        "Morning light on the old harbour cranes.",
        Extra::Photos(&[Pic::HarbourCranes]),
    ),
    (
        "Should notifications be grouped by default?",
        Extra::Poll(&["Yes", "No", "Let me choose"], "1 day left"),
    ),
    (
        "Our app now opens in 280ms on a 5 year old phone. Took a year. Worth it.",
        Extra::None,
    ),
    (
        "Writing docs is just explaining your code to a future, more tired you.",
        Extra::None,
    ),
    (
        "Abstract Tuesday. Shapes, colours, no meaning, all vibes.",
        Extra::Photos(&[Pic::AbstractTuesday]),
    ),
    (
        "Hot chocolate and a hard bug. A winter tradition.",
        Extra::None,
    ),
    (
        "New talk: 'Springs all the way down'. Slides and code in the link.",
        Extra::Link(
            "felix.motion",
            "Springs all the way down: motion that feels physical",
        ),
    ),
    (
        "When the build passes on the first try I get suspicious.",
        Extra::None,
    ),
    (
        "Weekend trip to the lakes. No laptop. Mostly.",
        Extra::Photos(&[
            Pic::LakeMirror,
            Pic::AlpineLake,
            Pic::LakeDusk,
            Pic::TrailDawn,
        ]),
    ),
    (
        "If you can't explain it in one sentence, you don't understand it yet. (This took me three sentences.)",
        Extra::None,
    ),
    (
        "We replaced 12 modals with inline editing. Support tickets dropped by half.",
        Extra::Quote,
    ),
    (
        "Ordered a mechanical keyboard. Now everyone in the call knows when I'm typing.",
        Extra::None,
    ),
    (
        "Hello Paraphrase! First post from a GPUI app on my phone. #parallax #rust",
        Extra::None,
    ),
];

/// Short replies dealt under the posts.
const REPLIES: [&str; 36] = [
    "This is the way.",
    "Saving this for later.",
    "Okay but this is genuinely useful, thanks for sharing",
    "Can confirm, did this last week, never going back",
    "The cat deserves a raise",
    "I felt this in my bones",
    "Respectfully, no. But also yes.",
    "Source code or it didn't happen",
    "We tried this and it worked better than expected",
    "Adding to the team wiki immediately",
    "Wait, how did you get it to run on the web too?",
    "lol same",
    "Bookmarked. Reading on the train tomorrow.",
    "The spring physics are chef's kiss",
    "Is there a blog post coming?",
    "Our team argued about this for an hour today",
    "Strong agree on the skeletons",
    "This aged well",
    "Love the colours on this one",
    "Ship it!",
    "Can you share the settings?",
    "My designer just sent me this, so I guess it's law now",
    "Hard disagree, but I respect the commitment",
    "First try? Impressive.",
    "Running this on my phone right now, it's smooth",
    "Please do a thread on the HDR bit",
    "How long did that take?",
    "This made my morning",
    "Somebody pin this",
    "Accessibility folks unite",
    "The real bug was the friends we made along the way",
    "Docs are love",
    "Is that the lake district?",
    "Need this as a wallpaper",
    "Bold of you to deploy on a Friday",
    "Thank you for saying it",
];

/// (category, topic, posts). To add a trend: a row.
const TRENDS: [(&str, &str, u32); 14] = [
    ("Technology · Trending", "#parallax", 48_200),
    ("Trending in Rust", "GPUI", 12_900),
    ("Programming · Trending", "Predictive back", 8_430),
    ("Design · Trending", "Springs", 22_100),
    ("Trending", "#HDR", 31_700),
    ("Technology · Trending", "Dynamic Type", 5_210),
    ("Trending in Coffee", "Midnight Merge", 3_900),
    ("Startups · Trending", "Driftwood", 9_870),
    ("Trending", "Friday deploys", 15_400),
    ("Technology · Trending", "WebGPU", 27_300),
    ("Design · Trending", "Kerning", 4_120),
    ("Trending in Cats", "Pixel the Cat", 61_000),
    ("Programming · Trending", "#rustlang", 39_800),
    ("Trending", "Skeleton screens", 2_870),
];

/// (with, messages as (mine, text)). To add a conversation: a row.
type ChatRow = (UserId, &'static [(bool, &'static str)]);
const CHATS: [ChatRow; 10] = [
    (
        1,
        &[
            (false, "did you see the HDR sunset post?"),
            (true, "yes!! on my phone it actually glows"),
            (false, "how does it even do that on the web"),
            (true, "float surface + extended sRGB, it's wild"),
            (false, "ok I'm switching our app over this weekend"),
        ],
    ),
    (
        2,
        &[
            (true, "the like pop feels great now"),
            (false, "right? 1.3x at 40%, then settle"),
            (false, "took me way too long to tune"),
            (true, "worth it"),
        ],
    ),
    (
        3,
        &[
            (false, "can I steal your type ramp"),
            (true, "it's X's sizes in Geist, take it"),
            (false, "legend"),
        ],
    ),
    (
        5,
        &[
            (false, "coffee next week?"),
            (true, "always. tuesday?"),
            (false, "tuesday works"),
            (false, "bring the tide clock prototype"),
        ],
    ),
    (
        10,
        &[
            (
                false,
                "ran Paraphrase with TalkBack, the rows read really well",
            ),
            (true, "thank you for testing!"),
            (false, "one thing: the share button needs a label"),
            (true, "fixing now"),
        ],
    ),
    (
        13,
        &[
            (true, "how did the migration go"),
            (false, "deleted 30k lines"),
            (false, "nothing broke"),
            (true, "suspicious"),
            (false, "VERY suspicious"),
        ],
    ),
    (
        21,
        &[
            (false, "Dynamic Type works on the posts?"),
            (true, "every text role follows the OS scale"),
            (false, "finally"),
        ],
    ),
    (
        24,
        &[
            (false, "predictive back on the post detail is so smooth"),
            (true, "the page shrinks with your thumb, right?"),
            (false, "yes!!"),
        ],
    ),
    (
        36,
        &[(false, "mrrp"), (true, "hello pixel"), (false, "mrrrrp")],
    ),
    (
        29,
        &[
            (false, "sent you $20 for the coffee"),
            (true, "you didn't have to!"),
            (false, "gas money for your brain"),
        ],
    ),
];

/// The money screen's activity. To add an item: a row.
const ACTIVITY: [(Party, &str, i64, &str); 10] = [
    (
        Party::Person(29),
        "gas money for your brain",
        2_000,
        "Today",
    ),
    (
        Party::Merchant {
            name: "Night Owl Coffee",
            kind: "Food & Drink",
        },
        "Midnight Merge, 2 bags",
        -4_221,
        "Today",
    ),
    (
        Party::Merchant {
            name: "Checking 4242",
            kind: "Transfer",
        },
        "Monthly savings",
        120_000,
        "Yesterday",
    ),
    (Party::Person(1), "team lunch", -10_000, "Yesterday"),
    (
        Party::Merchant {
            name: "Byte Bakery",
            kind: "Subscriptions",
        },
        "Tutorials, yearly",
        -3_599,
        "Dec 8",
    ),
    (
        Party::Merchant {
            name: "Paraphrase Pro",
            kind: "Creator payout",
        },
        "Earnings from your posts",
        55_634,
        "Dec 7",
    ),
    (Party::Person(5), "tide clock deposit", -7_500, "Dec 6"),
    (
        Party::Merchant {
            name: "Pebble Labs",
            kind: "Software",
        },
        "Team plan",
        -1_200,
        "Dec 5",
    ),
    (
        Party::Person(11),
        "cat illustration commission",
        -18_000,
        "Dec 3",
    ),
    (
        Party::Merchant {
            name: "Checking 8910",
            kind: "Direct deposit",
        },
        "Salary",
        250_000,
        "Dec 1",
    ),
];

/// (title, topic, live). To add a space: a row.
const SPACES: [(&str, &str, bool); 6] = [
    (
        "Native-feeling apps without six codebases",
        "Technology",
        true,
    ),
    ("Springs vs curves: the great debate", "Design", true),
    ("Late-night Rust office hours", "Programming", true),
    (
        "Coffee & code: morning standup for everyone",
        "Lifestyle",
        false,
    ),
    ("HDR on the web: what actually works", "Technology", false),
    ("Founders talk: shipping with tiny teams", "Startups", false),
];

// social: Explore, notifications, messages and chat (the social lane). Tables first, then what `Social::new` deals.

/// Explore's spotlight carousel: (category, headline, posts, picture, what a tap searches). To add a card: a row.
const SPOTLIGHT: [(&str, &str, u32, Style, &str); 4] = [
    (
        "Technology · LIVE",
        "One Rust codebase now ships to six platforms",
        48_200,
        Style::Orbits,
        "#parallax",
    ),
    (
        "Design · Trending",
        "Why springs beat curves for interfaces",
        22_100,
        Style::Waves,
        "Springs",
    ),
    (
        "Photography · Trending",
        "HDR sunsets are taking over everyone's feeds",
        31_700,
        Style::Landscape,
        "#HDR",
    ),
    (
        "Coffee · This week",
        "Midnight Merge: the roast built for late deploys",
        3_900,
        Style::Mesh,
        "Midnight Merge",
    ),
];

/// Explore's topic cards: (topic, picture). To add a topic: a row.
const TOPICS: [(&str, Style); 8] = [
    ("Rust", Style::Bauhaus),
    ("Design", Style::Waves),
    ("Photography", Style::Landscape),
    ("Space", Style::Orbits),
    ("Coffee", Style::Mesh),
    ("Motion", Style::Marble),
    ("Startups", Style::Bauhaus),
    ("Cats", Style::Marble),
];

/// Explore's News, Sports and Entertainment tabs: (tab, category, headline, posts). To add one: a row.
pub const HEADLINES: [(&str, &str, &str, u32); 12] = [
    (
        "News",
        "Technology · LIVE",
        "Open-source UI toolkit reaches 1.0",
        18_400,
    ),
    (
        "News",
        "Science · Trending",
        "Aurora visible far south tonight",
        54_000,
    ),
    (
        "News",
        "Business · Trending",
        "Tiny teams, big launches",
        7_200,
    ),
    (
        "News",
        "Technology · Trending",
        "Browser GPUs go mainstream",
        12_300,
    ),
    (
        "Sports",
        "Basketball · LIVE",
        "Harbor City vs Northgate",
        88_100,
    ),
    (
        "Sports",
        "Football · Trending",
        "Late winner settles the derby",
        41_500,
    ),
    (
        "Sports",
        "Cycling · Trending",
        "Mountain stage shakes up the race",
        9_600,
    ),
    (
        "Sports",
        "Esports · LIVE",
        "Grand final goes to game five",
        23_900,
    ),
    (
        "Entertainment",
        "Music · Trending",
        "Surprise album drops at midnight",
        120_000,
    ),
    (
        "Entertainment",
        "Film · Trending",
        "Animated short wins the festival",
        15_200,
    ),
    (
        "Entertainment",
        "Television · Trending",
        "Season finale theories",
        33_800,
    ),
    (
        "Entertainment",
        "Gaming · Trending",
        "Cozy farming sequel announced",
        27_400,
    ),
];

/// The search field's recent searches, newest first. To add one: a row.
pub const RECENT_SEARCHES: [&str; 4] = ["#parallax", "springs vs curves", "Lena Okoye", "#HDR"];

/// Message requests from people the viewer doesn't follow: (who, their message, minutes ago). To add one: a row.
pub const REQUESTS: [(UserId, &str, u32); 3] = [
    (
        17,
        "hey! loved your talk on motion, could I ask a few questions?",
        95,
    ),
    (26, "are you hiring for the web side?", 640),
    (33, "want to co-host a Space next week?", 2_300),
];

/// What the other person says after typing, in turn, to each message the viewer sends. To add one: a row.
pub const CHAT_REPLIES: [&str; 6] = [
    "haha yes",
    "ok that's amazing",
    "sending this to the team rn",
    "wait really??",
    "🔥🔥🔥",
    "let's do it",
];

/// Posts shared inside conversations: (chat, after its message, sent by the viewer, post). To add one: a row.
pub const SHARES: [(ChatId, usize, bool, PostId); 4] = [
    (0, 0, false, 1),
    (1, 1, true, 0),
    (3, 2, false, 6),
    (5, 2, true, 9),
];

/// How long ago a notification may be and still count as unread: the tab bar's badge.
pub const UNREAD_MINUTES: u32 = 6 * 60;

/// A spotlight card: a headline over a wide picture.
#[derive(Clone)]
pub struct Spotlight {
    pub category: &'static str,
    pub title: &'static str,
    pub posts: u32,
    pub art: Art,
    /// What tapping the card searches for.
    pub query: &'static str,
}

/// A topic card: its name over a picture.
#[derive(Clone)]
pub struct Topic {
    pub name: &'static str,
    pub art: Art,
}

/// The social lane's generated pieces (pictures are made once, here).
#[derive(Clone)]
pub struct Social {
    pub spotlight: Vec<Spotlight>,
    pub topics: Vec<Topic>,
}

impl Social {
    fn new() -> Self {
        Social {
            spotlight: SPOTLIGHT
                .iter()
                .enumerate()
                .map(|(i, (category, title, posts, style, query))| Spotlight {
                    category,
                    title,
                    posts: *posts,
                    query,
                    art: Art::sized(*style, 4_001 + i as u64 * 97, 16. / 9., 720.),
                })
                .collect(),
            topics: TOPICS
                .iter()
                .enumerate()
                .map(|(i, (name, style))| Topic {
                    name,
                    art: Art::sized(*style, 7_001 + i as u64 * 31, 3. / 2., 240.),
                })
                .collect(),
        }
    }
}

impl Store {
    /// Notifications new since the viewer last looked: the Notifications tab's badge.
    pub fn unread_notifications(&self) -> usize {
        self.notifications
            .iter()
            .filter(|n| n.minutes < UNREAD_MINUTES)
            .count()
    }
}

// money: the wallet's tables beyond `ACTIVITY` (the money lane). Read straight by src/screens/money.rs.

/// Requests waiting on the person: (from, memo, cents, when). To add one: a row.
pub const MONEY_REQUESTS: [(UserId, &str, i64, &str); 4] = [
    (5, "concert tickets, row F", 6_400, "2h"),
    (12, "pizza friday (3 slices)", 1_850, "Yesterday"),
    (27, "cabin weekend, your share", 21_000, "Dec 9"),
    (16, "the book I lent you lost", 2_399, "Dec 4"),
];

/// The person's cards: (name, last four, kind, frozen). To add one: a row.
pub const MONEY_CARDS: [(&str, &str, &str, bool); 3] = [
    ("Paraphrase Card", "4242", "Virtual · Debit", false),
    ("Paraphrase Card", "8910", "Physical · Debit", false),
    ("Travel card", "0071", "Virtual · Single use", true),
];

/// The spending budget per range: (range, spent cents, limit cents). Order = the range buttons'. To add: a row.
pub const MONEY_BUDGETS: [(&str, i64, i64); 3] = [
    ("Week", 31_240, 50_000),
    ("Month", 124_015, 200_000),
    ("Year", 1_712_480, 2_400_000),
];

// spaces: when the rooms that are not live start (the spaces lane), by space id; live rooms show "LIVE".

/// Start times per space (`SPACES` order). To add a space: a row in both.
pub const SPACE_TIMES: [&str; 6] = [
    "Live",
    "Live",
    "Live",
    "Tomorrow, 8:00 AM",
    "Fri, 6:30 PM",
    "Sat, 11:00 AM",
];

// prism: the assistant's canned answers (the prism lane), picked by words in the question. No model, no network.

/// One block of a Prism answer, streamed word by word.
pub enum Block {
    Heading(&'static str),
    Para(&'static str),
    Bullets(&'static [&'static str]),
    /// A Rust snippet, set in mono.
    Code(&'static str),
}

pub struct Answer {
    /// Lower-case words in a question that pick this answer; empty for the fallback.
    pub keys: &'static [&'static str],
    pub blocks: &'static [Block],
    /// People cited (the sources chip) and how many sources it read.
    pub sources: &'static [UserId],
    pub read: u32,
}

/// The chips on Prism's first page; each asks its question. To add one: a row (with an answer whose keys match).
pub const PRISM_SUGGESTIONS: [&str; 6] = [
    "What is Parallax?",
    "How does glass work?",
    "Animate a number counter",
    "Put 3D in a GPUI app",
    "Ship my app to Android",
    "Show a native alert",
];

/// Keyword → answer: the first row with a key in the question wins; the last row (no keys) is the fallback. To add
/// an answer: a row before the fallback.
pub const PRISM_ANSWERS: [Answer; 7] = [
    Answer {
        keys: &["glass", "blur", "material", "frost"],
        blocks: &[
            Block::Para(
                "Glass in Parallax is a backdrop material: the element draws a refracted, frosted copy of whatever sits behind it, like CSS backdrop-filter but with a bezel, light and shadow.",
            ),
            Block::Heading("The short version"),
            Block::Bullets(&[
                "BackdropMaterial::glass() is the house finish; clear() has no frost, frosted(radius) only blurs.",
                "GlassGroup melts nearby panes into one liquid shape as they move.",
                "It degrades, never breaks: GL draws blur only, reduce transparency draws a solid colour.",
            ]),
            Block::Code(
                "div()\n    .rounded(px(16.))\n    .p_4()\n    .backdrop(BackdropMaterial::glass())\n    .child(\"Glass\")",
            ),
            Block::Para(
                "Themes give each surface a material too, so a look like Liquid27 turns menus and sheets to glass without touching your code.",
            ),
        ],
        sources: &[25, 3, 17],
        read: 14,
    },
    Answer {
        keys: &[
            "counter",
            "animate",
            "animation",
            "spring",
            "motion",
            "number",
        ],
        blocks: &[
            Block::Para(
                "Any value can animate: keep the target in your state and ask the window for the value on its way there. Change the target and it springs.",
            ),
            Block::Code(
                "let shown = window.animated(\n    \"balance\",\n    self.cents as f32,\n    Timing::new(ms(900), EASE_OUT),\n    cx,\n);\nText::display(money(shown as i64))",
            ),
            Block::Heading("Why it feels right"),
            Block::Bullets(&[
                "Springs retarget mid-flight, so a second change never jumps.",
                "Reduce motion is honoured: the value lands at once.",
                "The same call takes Pixels, colours and points.",
            ]),
            Block::Para(
                "The Money screen counts its balance this way when it opens and after every payment.",
            ),
        ],
        sources: &[2, 28],
        read: 9,
    },
    Answer {
        keys: &["3d", "wgpu", "viewport", "cube", "bevy"],
        blocks: &[
            Block::Para(
                "parallax-3d gives you a Viewport3d: your wgpu renderer draws into a surface of its own that GPUI shows through a native-view hole, on every target but X11.",
            ),
            Block::Code(
                "let stage = Viewport3d::new(LitCube::default(), window, cx);\ndiv().h(px(320.)).child(stage.clone())",
            ),
            Block::Heading("Your own renderer"),
            Block::Bullets(&[
                "init gets GPUI's own wgpu device, queue and the surface format.",
                "render returns Next::Frame to animate, Next::Idle to rest.",
                "Opaque GPUI elements can sit on top; nothing blends over the 3D.",
            ]),
            Block::Para(
                "The live stage in Spaces is one: three sheared bars of the Parallax mark, ray-marched in a shader and bouncing to the room's voices.",
            ),
        ],
        sources: &[25, 12, 37],
        read: 11,
    },
    Answer {
        keys: &["android", "ship", "apk", "phone", "ios", "build"],
        blocks: &[
            Block::Para(
                "One command per target. cargo parallax reads parallax.toml, makes the Gradle or Xcode project for you and runs it.",
            ),
            Block::Code(
                "cargo parallax run android   # emulator or phone\ncargo parallax run ios --device\ncargo parallax run web",
            ),
            Block::Heading("What you get on Android"),
            Block::Bullets(&[
                "GPUI on the UI thread, drawn by wgpu on Vulkan with a GL fallback.",
                "Flutter's touch, keyboard and IME glue, ported as Java.",
                "Android's own colour emoji and TalkBack through AccessKit.",
            ]),
        ],
        sources: &[3, 31, 25],
        read: 17,
    },
    Answer {
        keys: &["alert", "native", "dialog", "share", "picker"],
        blocks: &[
            Block::Para(
                "parallax-native-ui asks the OS: a real UIAlertController on iOS, an AlertDialog on Android, and a GPUI dialog where the OS has none.",
            ),
            Block::Code(
                "let answer = alert(window, cx, Alert::new(\"Send $42?\")\n    .button(AlertButton::cancel(\"Cancel\"))\n    .button(AlertButton::new(\"Send\")));\ncx.spawn(async move |_| {\n    if let Ok(Some(1)) = answer.await { /* send */ }\n}).detach();",
            ),
            Block::Bullets(&[
                "Every call answers once, as a Task.",
                "share, pick_images, pick_date and save_file work the same way.",
            ]),
        ],
        sources: &[7, 20],
        read: 6,
    },
    Answer {
        keys: &["parallax", "what", "gpui", "why"],
        blocks: &[
            Block::Para(
                "Parallax takes GPUI to every screen: the same Rust app runs on iOS, Android, the web, macOS, Windows and Linux, drawn by the GPU with one codebase.",
            ),
            Block::Heading("What it adds"),
            Block::Bullets(&[
                "An Android backend and touch on every desktop.",
                "Widgets whose look is theme data, with OS looks as presets.",
                "Motion: springs, chains, shared elements and page transitions.",
                "Glass, HDR, native views and 3D as plugins.",
            ]),
            Block::Code(
                "fn main() -> Result<(), parallax::Error> {\n    parallax::app(\"Hello\", Hello::new)\n}",
            ),
            Block::Para("This app, Paraphrase, is built with it."),
        ],
        sources: &[25, 2, 9],
        read: 21,
    },
    Answer {
        keys: &[],
        blocks: &[
            Block::Para(
                "Good question. I only know about Parallax here, so here is where I would start.",
            ),
            Block::Bullets(&[
                "Widgets: buttons, fields, sheets and menus, styled by the theme.",
                "Motion: window.animated for values, chains for effects.",
                "Plugins: native UI, 3D and the CSS-style motion helpers.",
            ]),
            Block::Code("cargo parallax new my-app\ncd my-app && cargo parallax run"),
            Block::Para("Ask me about glass, 3D, animation or shipping to a phone."),
        ],
        sources: &[25],
        read: 4,
    },
];
