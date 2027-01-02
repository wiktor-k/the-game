//! What's said, asked or thought, drawn as the game shows it, for a hover.

use std::{collections::BTreeMap, path::Path};

use base64::{Engine, prelude::BASE64_STANDARD};
use embedded_graphics::{
    pixelcolor::{Rgb565, Rgb888},
    prelude::*,
};
use script::{Expr, MAX_CHOICES, Picture, Pos};
use ui::{
    Look, Sheet,
    dialogue::Dialogue,
    lineup::{Lineup, Someone, WALKING, WHOLE},
    pictures::{self, GOLD, ITEM_ICONS, KEY_ICONS},
    scaled::Scaled,
};

use crate::complete::{Data, context};

/// The screen, square, and how many of its pixels make one of the game's.
const SIDE: u32 = 240;
const SCALE: u32 = 2;
/// The gap between two boxes, in the screen's pixels.
const GAP: usize = 8;
/// What amounts only known as the game's played are shown as: the
/// least, the usual, the most and the step.
const MADE_UP: [u32; 4] = [50, 100, 500, 10];

/// The text `at` bytes into `src`, a script of the game in `root`, as the
/// game shows it, in Markdown: all its boxes, one under another; a question
/// with its choices, a code half entered, at random, or the usual amount
/// of money or an item. `own` are the script's consts.
pub fn preview(
    src: &str,
    at: usize,
    own: Vec<(String, String)>,
    data: &Data,
    root: &Path,
) -> Option<String> {
    let (.., word) = context(src, at);
    if !word.starts_with('"') {
        return None;
    }
    let pos = position(src, at - word.len());
    let forms = script::each_row(&script::read(src).ok()?, &data.cards).ok()?;
    let form = shown_by(&forms, pos)?;
    let defs = script::Defs {
        items: &data.items,
        consts: &data.consts,
        characters: &data.characters,
        ..script::Defs::default()
    };
    let names = script::names(own, defs).ok()?;
    let form = script::fill_all(form, &names, &data.items).ok()?;
    let whole = Whole::of(&form);
    let shown = Shown::of(&form, pos, &whole)?;
    let made_up = match shown.made_up {
        true => "\n\n*Some amounts are made up: they depend on the game.*",
        false => "",
    };
    let image = BASE64_STANDARD.encode(shown.image(data, root)?);
    Some(format!(
        "![As the game shows it](data:image/png;base64,{image}){made_up}"
    ))
}

/// The characters of the game in `root` as `(choose-party)` shows them, in
/// Markdown: the first ones walk, the others wait.
pub fn choosing(data: &Data, root: &Path) -> Option<String> {
    let sheets: Vec<(u32, Vec<u8>)> = (data.characters.iter())
        .map(|c| {
            let sprite = |kind: &str| {
                let path = Path::new("Actor").join(kind).join(&c.sprite);
                pictures::decode(&pictures::asset(root, path.join("SpriteSheet.png"))).ok()
            };
            let sprite = sprite("Character").or_else(|| sprite("Monster"));
            sprite.map_or((16, Vec::new()), |image| {
                (image.width, pictures::to_bytes(&image.pixels))
            })
        })
        .collect();
    let sheets: Vec<Sheet> = sheets.iter().map(sheet).collect();
    let all: Vec<Someone> = (data.characters.iter().zip(&sheets))
        .filter(|(_, sprite)| sprite.size().height > 0)
        .map(|(c, sprite)| Someone {
            sprite,
            up: true,
            name: &c.name,
            hp: (c.hp, c.max_hp),
            mp: (c.mp, c.max_mp),
            new: false,
        })
        .collect();
    let waiting = all.get(WALKING..).unwrap_or_default();
    let lineup = Lineup {
        walking: std::array::from_fn(|n| all.get(n).copied()),
        from: [Point::zero(); WALKING],
        apart: WHOLE,
        place: Some(WALKING - 1),
        waiting,
        down: if waiting.is_empty() { 0 } else { WHOLE },
        pick: (!waiting.is_empty()).then_some(0),
        swap: None,
        tick: 0,
    };
    let mut screen = Screen::new();
    let drawn = &mut Scaled::new(&mut screen, SCALE);
    let (Ok(()), Ok(())) = (lineup.draw(drawn), lineup.draw_buttons(drawn));
    let image = BASE64_STANDARD.encode(png(&screen.cropped())?);
    Some(format!(
        "![As the game shows it](data:image/png;base64,{image})"
    ))
}

/// The line and column `at` bytes into `src`, as the reader counts them.
fn position(src: &str, at: usize) -> Pos {
    let line = src[..at].rfind('\n').map_or(0, |i| i + 1);
    Pos::new(
        src[..at].matches('\n').count() + 1,
        src[line..at].chars().count() + 1,
    )
}

/// The command among `forms` that shows the text at `pos` in a box on the
/// map: one of its texts, or a choice's.
fn shown_by(forms: &[Expr], pos: Pos) -> Option<&Expr> {
    // The lists the text's in, from the innermost.
    fn around<'a>(expr: &'a Expr, pos: Pos, lists: &mut Vec<&'a Expr>) -> bool {
        match expr {
            Expr::Str(_, at) => *at == pos,
            Expr::List(list, _) => {
                let found = list.iter().any(|e| around(e, pos, lists));
                if found {
                    lists.push(expr);
                }
                found
            }
            _ => false,
        }
    }
    let mut lists = Vec::new();
    forms.iter().any(|form| around(form, pos, &mut lists));
    // In a battle it's a message, not a box.
    if lists.iter().any(|list| head(list) == Some("monster")) {
        return None;
    }
    let list = *lists.first()?;
    if head(list).is_some_and(|head| {
        [
            "say",
            "think",
            "page",
            "ask",
            "ask-money",
            "ask-item",
            "code",
        ]
        .contains(&head)
    }) {
        return Some(list);
    }
    // A choice, maybe behind a guard, or what B does.
    let choice = matches!(list, Expr::List(list, _) if matches!(&list[..], [Expr::Str(..), ..]));
    if !choice && head(list) != Some("else") {
        return None;
    }
    let asks = |list: &&&Expr| !matches!(head(list), Some("when" | "unless"));
    let asked = lists[1..].iter().find(asks)?;
    matches!(head(asked), Some("ask" | "ask-money" | "ask-item")).then_some(*asked)
}

/// The command a list starts with.
fn head(expr: &Expr) -> Option<&str> {
    match expr {
        Expr::List(list, _) => match list.first()? {
            Expr::Symbol(head, _) => Some(head),
            _ => None,
        },
        _ => None,
    }
}

/// What `(name what …)` among a command's arguments gives.
fn given<'a>(form: &'a Expr, name: &str) -> Option<&'a Expr> {
    let Expr::List(args, _) = form else {
        return None;
    };
    match args.iter().find(|arg| head(arg) == Some(name))? {
        Expr::List(parts, _) => parts.get(1),
        _ => None,
    }
}

fn text(expr: &Expr) -> Option<&str> {
    match expr {
        Expr::Str(text, _) => Some(text),
        _ => None,
    }
}

/// A question's choices among `arms`, those behind guards too, and where
/// they are.
fn choices(arms: &[Expr]) -> Vec<(&str, Pos)> {
    let choices = arms.iter().map(|arm| match arm {
        Expr::List(list, _) => match (head(arm), &list[..]) {
            (Some("when" | "unless"), [_, _, arms @ ..]) => choices(arms),
            (None, [Expr::Str(text, at), ..]) => vec![(text.as_str(), *at)],
            _ => Vec::new(),
        },
        _ => Vec::new(),
    });
    choices.flatten().collect()
}

/// What's put together from a command's texts: a page's lines, and what B
/// does when an amount's asked for, in capitals.
struct Whole {
    page: String,
    back: String,
}

impl Whole {
    fn of(form: &Expr) -> Self {
        let lines: Vec<&str> = match form {
            Expr::List(list, _) => list.iter().filter_map(text).collect(),
            _ => Vec::new(),
        };
        let back = given(form, "else").and_then(text).unwrap_or("no");
        Self {
            page: lines.join("\n"),
            back: back.to_uppercase(),
        }
    }
}

/// What a command shows.
struct Shown<'a> {
    dialogue: Dialogue<'a>,
    /// Whether amounts in it are [`MADE_UP`].
    made_up: bool,
    /// All its text, for the pictures in it.
    texts: Vec<&'a str>,
    /// The item it asks for so many of, and how many there are of it.
    item: Option<(&'a str, u32)>,
}

impl<'a> Shown<'a> {
    /// What `form` shows, of its texts the one at `pos` if it's one at a
    /// time; the arrow on the choice there.
    fn of(form: &'a Expr, pos: Pos, whole: &'a Whole) -> Option<Self> {
        let Expr::List(list, _) = form else {
            return None;
        };
        // The item it's about goes first.
        let (of, args) = match &list[1..] {
            [Expr::Symbol(item, _), args @ ..] if head(form) == Some("ask-item") => {
                (Some(item.as_str()), args)
            }
            args => (None, args),
        };
        let first = text(args.first()?)?;
        let (mut made_up, mut item) = (false, None);
        let mut texts = vec![first];
        let dialogue = match head(form)? {
            command @ ("say" | "think") => {
                let said = args.iter().find(|arg| arg.pos() == pos)?;
                texts = vec![text(said)?];
                let said = Dialogue::new(texts[0], None);
                match command {
                    "think" => said.thought(),
                    _ => said,
                }
            }
            "page" => {
                texts = vec![&whole.page];
                Dialogue::new(&whole.page, None).page()
            }
            "ask" => {
                let choices = choices(&args[1..]);
                texts.extend(choices.iter().map(|(text, _)| text));
                let shown = choices.iter().map(|&(text, _)| text);
                let mut ask = Dialogue::ask(first, None, shown.take(MAX_CHOICES).collect());
                let chosen = choices.iter().position(|&(_, at)| at == pos);
                for _ in 0..chosen.unwrap_or(0) {
                    ask.move_choice(true);
                }
                ask
            }
            "code" => {
                let Expr::List(arm, _) = args.get(1)? else {
                    return None;
                };
                let Some(Expr::List(code, _)) = arm.first() else {
                    return None;
                };
                let mut asked = Dialogue::code(first, None, code.len());
                for _ in 0..code.len().div_ceil(2) {
                    asked.enter(fastrand::u8(..script::NOTES.len() as u8));
                }
                asked
            }
            "ask-money" | "ask-item" => {
                let mut amount = |expr: Option<&Expr>, n: usize| match expr {
                    Some(Expr::Int(n, _)) => u32::try_from(*n).unwrap_or(1).max(1),
                    _ => {
                        made_up = true;
                        MADE_UP[n]
                    }
                };
                let least = amount(args.get(1), 0);
                let usual = amount(args.get(2), 1).max(least);
                let most = amount(args.get(3), 2).max(usual);
                let step = given(form, "step").map_or(least, |step| amount(Some(step), 3));
                // As many as may be asked for.
                if let Some(of) = of {
                    (item, made_up) = (Some((of, most)), true);
                }
                Dialogue::offer(first, None, (least, usual, most, step), &whole.back)
            }
            _ => return None,
        };
        Some(Self {
            dialogue,
            made_up,
            texts,
            item,
        })
    }

    /// Its boxes, one under another, as a PNG: as the last thing on an
    /// empty screen, all of the text up.
    fn image(mut self, data: &Data, root: &Path) -> Option<Vec<u8>> {
        let read = |path: &Path| pictures::decode(&pictures::asset(root, path));
        // One that can't be read is left out.
        let bytes = |image: Option<pictures::Image>| match image {
            Some(image) => (image.width, pictures::to_bytes(&image.pixels)),
            None => (1, pictures::to_bytes(&[script::TRANSPARENT])),
        };
        let keys = KEY_ICONS.map(|(_, path)| bytes(read(Path::new(path)).ok()));
        let coin = bytes(read(Path::new(GOLD)).ok());
        let asked = self.item.and_then(|(id, have)| {
            let item = data.items.iter().position(|item| item.id == id)?;
            Some((item, have))
        });
        if let Some((item, have)) = asked {
            self.dialogue = self.dialogue.of(item, have);
        }
        let signs = read(Path::new(pictures::SIGNS)).ok();
        let cut = signs.map_or(Vec::new(), |all| pictures::cut(&all, pictures::SIGN_SIDE));
        let signs: Vec<(u32, Vec<u8>)> = (cut.iter().cloned())
            .map(|sign| bytes(Some(sign)))
            .collect();
        let pictured = self.texts.iter().flat_map(|text| text.chars());
        let pictured = pictured.filter_map(|c| match Picture::of(c)? {
            Picture::Item(n) => Some(n),
            Picture::Button(_) | Picture::Rune(_) => None,
        });
        let pictured = pictured.chain(asked.map(|(item, _)| item));
        let icons = pictured.filter_map(|n| {
            let item = data.items.get(n)?;
            if let Some(rune) = item.rune {
                return Some((n, signs.get(usize::from(rune.0))?.clone()));
            }
            if !item.joined.is_empty() {
                let runes = script::Board::one_piece(&item.joined);
                let runes = (runes.cells(0))
                    .map(|(r, c, rune)| Some((r, c, cut.get(usize::from(rune.0))?)))
                    .collect::<Option<Vec<_>>>()?;
                return Some((n, bytes(Some(pictures::piece(&runes)))));
            }
            let mut icon = read(&Path::new(ITEM_ICONS).join(&item.icon)).ok()?;
            if let Some(tint) = item.tint {
                icon = pictures::tinted(&icon, tint, true);
            }
            Some((n, bytes(pictures::trimmed(&icon))))
        });
        let icons: BTreeMap<usize, (u32, Vec<u8>)> = icons.collect();
        let keys = keys.each_ref().map(sheet);
        let [buttons @ .., empty] = &keys;
        let coin = sheet(&coin);
        let icons: BTreeMap<usize, Sheet> =
            icons.iter().map(|(&n, icon)| (n, sheet(icon))).collect();
        let runes: Vec<Sheet> = signs.iter().map(sheet).collect();
        let look = Look {
            keys: buttons.each_ref(),
            empty,
            coin: &coin,
            item: &|n| icons.get(&n),
            runes: &runes,
        };

        let width = SIDE / SCALE;
        let mut rows: Vec<Row> = Vec::new();
        loop {
            self.dialogue.show_all();
            let mut screen = Screen::new();
            let drawn = &mut Scaled::new(&mut screen, SCALE);
            let Ok(()) = self.dialogue.draw(drawn, false, 0, &look);
            if !rows.is_empty() {
                rows.extend(vec![[None; SIDE as usize]; GAP]);
            }
            rows.extend(screen.cropped());
            // On to the next box; what's asked is all in one.
            if self.dialogue.asking(width) || self.dialogue.advance(width) {
                break;
            }
        }
        png(&rows)
    }
}

/// A picture's width and bytes, to draw.
fn sheet((width, bytes): &(u32, Vec<u8>)) -> Sheet<'_> {
    Sheet::new(*width, bytes)
}

/// A row of the screen's pixels, `None` where nothing's drawn.
type Row = [Option<Rgb565>; SIDE as usize];

/// The screen, with nothing on it but what's drawn.
struct Screen {
    rows: Vec<Row>,
}

impl Screen {
    fn new() -> Self {
        Self {
            rows: vec![[None; SIDE as usize]; SIDE as usize],
        }
    }

    /// Its rows, from the first with something drawn to the last.
    fn cropped(self) -> Vec<Row> {
        let drawn = |row: &Row| row.iter().any(Option::is_some);
        let first = self.rows.iter().position(drawn).unwrap_or(0);
        let last = self.rows.iter().rposition(drawn).unwrap_or(0);
        self.rows[first..=last].to_vec()
    }
}

impl OriginDimensions for Screen {
    fn size(&self) -> Size {
        Size::new_equal(SIDE)
    }
}

impl DrawTarget for Screen {
    type Color = Rgb565;
    type Error = std::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        for Pixel(at, color) in pixels {
            let (Ok(x), Ok(y)) = (usize::try_from(at.x), usize::try_from(at.y)) else {
                continue;
            };
            if let Some(pixel) = self.rows.get_mut(y).and_then(|row| row.get_mut(x)) {
                *pixel = Some(color);
            }
        }
        Ok(())
    }
}

/// `rows` as a PNG, see-through where nothing's drawn.
fn png(rows: &[Row]) -> Option<Vec<u8>> {
    let pixels = rows.iter().flatten().flat_map(|pixel| match pixel {
        Some(color) => {
            let color = Rgb888::from(*color);
            [color.r(), color.g(), color.b(), 255]
        }
        None => [0; 4],
    });
    let mut file = Vec::new();
    let mut png = png::Encoder::new(&mut file, SIDE, rows.len() as u32);
    png.set_color(png::ColorType::Rgba);
    let mut writer = png.write_header().ok()?;
    writer.write_image_data(&pixels.collect::<Vec<u8>>()).ok()?;
    writer.finish().ok()?;
    Some(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What `src` shows for the text at `|` in it, told by `check`.
    fn shown<T>(src: &str, check: impl Fn(&Shown) -> T) -> Option<T> {
        let at = src.find('|').unwrap();
        let src = src.replace('|', "");
        let (.., word) = context(&src, at);
        let forms = script::read(&src).unwrap();
        let pos = position(&src, at - word.len());
        let form = shown_by(&forms, pos)?;
        Shown::of(form, pos, &Whole::of(form)).map(|shown| check(&shown))
    }

    /// `|` in `src` as the picture it has, for a game with no pictures of
    /// its own: its height.
    fn height(src: &str) -> Option<u32> {
        let at = src.find('|').unwrap();
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/game");
        let data = crate::data(&root, &Default::default());
        let hero = vec![("hero".to_owned(), "Someone".to_owned())];
        let shown = preview(&src.replace('|', ""), at, hero, &data, &root)?;
        let (_, image) = shown.split_once("base64,").unwrap();
        let image = BASE64_STANDARD.decode(image.split_once(')').unwrap().0);
        let image = std::io::Cursor::new(image.unwrap());
        let info = png::Decoder::new(image).read_info().unwrap();
        assert_eq!(info.info().width, SIDE);
        Some(info.info().height)
    }

    #[test]
    fn a_question_has_its_choices() {
        let asked = |src: &str| {
            shown(src, |shown| {
                let choices = shown.dialogue.choices().iter();
                let choices: Vec<String> = choices.map(|c| c.to_string()).collect();
                (choices.join(" "), shown.dialogue.choice())
            })
        };
        let all = |n| Some(("Yes Maybe No".to_owned(), n));
        let arms = r#"("Yes" (give apple)) (when met ("Maybe")) ("No")"#;
        assert_eq!(asked(&format!(r#"(ask "We|ll?" {arms})"#)), all(0));
        let on = arms.replace("Maybe", "May|be");
        assert_eq!(asked(&format!(r#"(ask "Well?" {on})"#)), all(1));
        // What a choice does isn't the question's.
        assert_eq!(
            asked(r#"(ask "Well?" ("Yes" (music "17 |- Fight")))"#),
            None
        );
    }

    #[test]
    fn money_is_the_usual_amount() {
        let offered =
            |src: &str| shown(src, |shown| (shown.dialogue.offering_now(), shown.made_up));
        let known = r#"(ask-money "How |much?" 10 50 100)"#;
        assert_eq!(offered(known), Some((Some(50), false)));
        let played = r#"(ask-money "Your |bid?" here:bid (+ here:bid 5) (money) (step 5))"#;
        assert_eq!(offered(played), Some((Some(MADE_UP[1]), true)));
    }

    /// So many of an item are asked for the same way, and how many there are
    /// is made up: as many as can be picked.
    #[test]
    fn an_item_is_the_usual_amount() {
        let src = r#"(ask-item apple "Your |bet?" 1 3 10 (else "pass"))"#;
        let asked = shown(src, |shown| shown.dialogue.offering_now());
        assert_eq!(asked, Some(Some(3)));
        let of = |src: &str| shown(src, |shown| shown.item.map(|(id, n)| (id.to_owned(), n)));
        assert_eq!(of(src), Some(Some(("apple".to_owned(), 10))));
        assert_eq!(of(r#"(ask-money "How |much?" 10 50 100)"#), Some(None));
        assert_eq!(height(src), height(r#"(ask-money "Your |bet?" 1 3 10)"#));
    }

    /// Half of a code's keys are in, the rest still to come.
    #[test]
    fn a_code_is_half_entered() {
        let code = r#"(code "The |code?" ((up up down down) (say "Yes.")) (else))"#;
        let entered = shown(code, |shown| shown.dialogue.entered_so_far().len());
        assert_eq!(entered, Some(2));
    }

    /// Each box is as tall as in the game, one under another; a page's is
    /// as tall as its lines.
    #[test]
    fn drawn_as_in_the_game() {
        let one = height(r#"(say "Hi, {hero}.|")"#).unwrap();
        let long = "Two boxes, as it takes more than three lines of eighteen letters.";
        assert_eq!(
            height(&format!(r#"(say "One." "{long}|")"#)),
            Some(2 * one + GAP as u32)
        );
        // Its bubble trails off above it.
        assert!(height(r#"(think "Hm|m.")"#).unwrap() > one);
        let page = height(r#"(page "One" "Two|" "Three" "Four")"#).unwrap();
        assert_eq!(page - one, 10 * SCALE);
        // Nothing in a battle, for a name there's none of, or what isn't
        // shown to anyone.
        assert_eq!(
            height(r#"(monster m "M" "S" (on turn (say "Gr|r.")))"#),
            None
        );
        assert_eq!(height(r#"(say "Hi, {nobody}.|")"#), None);
        assert_eq!(height(r#"(test "a |talk" (interact))"#), None);
    }
}
