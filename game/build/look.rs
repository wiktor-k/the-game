//! Pictures the game draws by itself: chests, bubbles, clouds, keys.

use super::*;

/// Notes the pictures the game's code names.
pub fn pictures(ctx: &mut Context) {
    for (name, path) in [
        ("CHEST", CHEST),
        ("GOLD", GOLD),
        ("ROCK", ROCK),
        ("BELL", BELL),
        ("DICE", DICE),
        ("BOARD_ICON", BOARD),
        ("LEAF", LEAF),
        ("RAIN", RAIN),
        ("RAIN_FLOOR", RAIN_FLOOR),
        ("SNOW", SNOW),
        ("CARD_ICON", CARD),
        ("JOURNAL_ICON", JOURNAL),
        ("EMOTE_WAIT", EMOTE_WAIT),
        ("EMOTE_BITE", EMOTE_BITE),
        ("EMOTE_MUSIC", EMOTE_MUSIC),
    ]
    .iter()
    .chain(&GARDEN)
    .chain(&BOOST_ICONS)
    .chain(&KEY_ICONS)
    {
        ctx.sheets.insert(name.to_string(), asset(path));
    }
    for (name, file) in EMOTE_BATTLE {
        ctx.sheets
            .insert(name.into(), asset(format!("Ui/Emote/{file}.png")));
    }
}

/// The runes scrolls are written in, `SIGNS`, by number; and those in one piece,
/// `JOINED`, in the order of their items, with their icons.
pub fn signs(ctx: &Context, out: &Path) -> String {
    let all = pictures::cut(&decode(&asset(pictures::SIGNS)), pictures::SIGN_SIDE);
    assert_eq!(all.len(), script::Rune::COUNT, "{}", pictures::SIGNS);
    let mut code = format!("pub static SIGNS: [Sheet; {}] = [\n", all.len());
    let sheet = |name: String, image: &pictures::Image| {
        let bin = out.join(name + ".bin");
        fs::write(&bin, to_bytes(&image.pixels)).unwrap();
        format!("Sheet::new({}, include_bytes!({bin:?}))", image.width)
    };
    for (n, image) in all.iter().enumerate() {
        writeln!(code, "    {},", sheet(format!("SIGN_{n}"), image)).unwrap();
    }
    code += "];\n";
    let joined = || ctx.items.iter().filter(|item| !item.joined.is_empty());
    code += "pub static JOINED: &[defs::Board] = &[\n";
    for item in joined() {
        let board = script::Board::one_piece(&item.joined);
        let (rows, joined) = (script::rust(&*board), board.joined());
        writeln!(code, "    defs::Board::made({rows}, {joined}),").unwrap();
    }
    code += "];\n";
    for item in joined() {
        let cells = script::Board::one_piece(&item.joined)
            .cells(0)
            .collect::<Vec<_>>();
        let signs: Vec<(usize, usize, &pictures::Image)> = (cells.into_iter())
            .map(|(row, column, rune)| (row, column, &all[usize::from(rune.0)]))
            .collect();
        let name = strip_name(&item.id);
        let sheet = sheet(name.clone(), &pictures::piece(&signs));
        writeln!(code, "pub static {name}: Sheet = {sheet};").unwrap();
    }
    code
}

/// What the icon of the runes in one piece with this `id` is called.
pub fn strip_name(id: &str) -> String {
    format!("ICON_{}", id.to_uppercase().replace('-', "_"))
}

/// A cloud's shadow as bits, and its middle, two pixels in from the edge,
/// darker.
pub fn cloud() -> String {
    let mut code = String::new();
    let cloud = decode(&asset(CLOUD));
    let height = cloud.pixels.len() as u32 / cloud.width;
    assert!(cloud.width <= 128, "{CLOUD}: at most 128 wide");
    let inside = |x: i32, y: i32| {
        (0..cloud.width as i32).contains(&x)
            && (0..height as i32).contains(&y)
            && cloud.pixels[(y as u32 * cloud.width + x as u32) as usize] != TRANSPARENT
    };
    let rows = |core: bool| -> Vec<u128> {
        (0..height as i32)
            .map(|y| {
                (0..cloud.width as i32)
                    .filter(|&x| match core {
                        false => inside(x, y),
                        true => (-2..=2).all(|d| inside(x + d, y) && inside(x, y + d)),
                    })
                    .fold(0, |row, x| row | 1 << x)
            })
            .collect()
    };
    writeln!(
        code,
        "/// A cloud's shadow, a row of bits each, bit x for column x; and its\n\
         /// middle, darker.\npub const CLOUD_SIZE: Size = Size::new({}, {height});\n\
         pub static CLOUD: [u128; {height}] = {:?};\npub static CLOUD_CORE: [u128; {height}] = {:?};",
        cloud.width,
        rows(false),
        rows(true),
    )
    .unwrap();
    code
}

/// Bubbles for a script's `(emote …)`, numbered as the pack's, and those the
/// game puts up by itself.
pub fn emotes(ctx: &mut Context) -> String {
    let mut code = String::new();
    let emotes: Vec<String> = (1..=script::EMOTES.len())
        .map(|n| {
            let path = asset(format!("Ui/Emote/emote{n}.png"));
            ctx.sheets.insert(format!("EMOTE{n}"), path);
            format!("&EMOTE{n}")
        })
        .collect();
    writeln!(
        code,
        "/// Bubbles for `(emote …)`, as `script::EMOTES` names them.\npub static EMOTES: [&Sheet; {}] = [{}];",
        emotes.len(),
        emotes.join(", ")
    )
    .unwrap();
    let emote = |name: &str| script::EMOTES.iter().position(|&e| e == name).unwrap();
    writeln!(
        code,
        "/// Over monsters a Lullaby put to sleep; over someone whose blow held back\n\
         /// is lost.\npub const SLEEPY: usize = {};\npub const DIZZY: usize = {};",
        emote("sleepy"),
        emote("dizzy")
    )
    .unwrap();
    writeln!(
        code,
        "/// Over monsters chatting, in turn; over one woken.\npub static CHATTER: [usize; 3] = [{}, {}, {}];\npub const ALERT: usize = {};",
        emote("dots"),
        emote("question"),
        emote("content"),
        emote("alert")
    )
    .unwrap();
    code
}
