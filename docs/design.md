# Design

The standard every part of Tabflip a person sees is held to: the list that shows while the shortcut is held, the Settings window and its controls, the menu bar item and its menu, the app icon. The bar is the work that wins Awwwards, the Webbys and the FWA: minimal, calm, intuitive, finished in every state. Every change meets it unasked.

Tabflip is an Alkaline Software product and reads as one of the studio's because it is drawn to the same rules. This file is Tabflip's whole standard: its accent, its icon's subject, its window's size, the parts it has and the helpers in its code that draw each pattern. A helper named in brackets is in `crates/tabflip-app/src/`.

## Rules

- **Calm.** One accent, orchid (`theme::ORCHID`), for what is on, in use, chosen, or the one thing a page is for. Nothing else competes with it. The list's accent is the person's choice of color, orchid unless they choose another, and marks the selected window alone; Settings keep the orchid whatever the list wears.
- **Everything fits.** Every section of Settings shows all it has without scrolling. The page still scrolls, for a window dragged shorter or what is added later; a new row that would push a section past the window means the section is reworked, not left to scroll.
- **Nothing jumps.** What appears, goes, opens, closes, grows, moves, fills or turns does so over a moment, with the pattern its neighbors use (Motion). A section's name fades with its page. A jump is a bug.
- **A press moves nothing.** A press on a button, a switch or a choice changes what is in its own place and nothing else: no row, card or page grows, shrinks or moves, by any amount. What a press has to say goes into room that is there in every state: the control's own words ("Checking…" on its button), a line that is under its row in every state (the shortcut's), or the empty room beside a row's name on the name's own line (`line_noted`). Such a note goes after a while, fading where it stands: Updates' "Up to date." and its link to the release's notes, and the system's refusal beside Launch at login, stand beside the name for six seconds (`NOTE_FOR`). A note of something still going on, a download's progress, stays while it goes on. A line that came under a row's name after a press grew the row and moved the card under it.
- **No pause at the end of a motion.** It runs into its place and stops, with no crawl or second step in its last frames.
- **Nothing slow is asked while a frame is built** (Motion, Frames).
- **Words are few.** A row's name says what it is. A line under it is there only where the name does not say it all, in a few plain words, and never repeats what the control shows.
- **Words are for everyone.** Tabflip is used in many languages; nothing says how it does in one of them.
- **One way to draw each thing.** A setting is a row on a card (`line`, `group`); on or off is a switch (`Motion::switch`); a choice among a few is `Motion::segmented`; a list of many drops down from a field (`field`, `menu.rs`); a button is a pill with an icon before its word (`widgets::choice_pill`); a key is a cap (`widgets::key_caps`, and `key_text` among words). A new control is a new pattern for every page, or it is not made.
- **Things line up.** Names start on one line, controls end on another, and the widest controls on a page start and end together (`CONTROL_W`). Every field, button and choice in a row is one height.
- **Every language.** A label never depends on English being short: controls grow to their words, and a page that fits in English fits in French and German. Each language is written as its own Mac writes it, with the system's names for its settings.
- **Both appearances, every state.** Light and dark are designed together, never one inverted: every color has a value in each. A change is looked at in both, and in every state it has: empty, waiting, refused, off, hover, pressed, mid-motion, a short window.
- **Readable.** Words read on their ground at 4.5 to 1 or better. A key is drawn as a key, never as code. Text on the list's accent turns dark on a pale color (`look::dark_text_on`), so any color the person picks can be read.
- **Look before saying it is done.** At all the change shows, hides or moves, in both appearances (Checking).

## The palette

### The neutrals

One set, in `themes/tabflip.json`, the studio's: near white with a trace of warmth for the page in the light appearance, the darkest ground the page in the dark one. Three things are kept apart by more than a shade: the frame, the page, and the accent.

| Role | Light | Dark |
|---|---|---|
| The page | `#FBFBFA` | `#1A1918` |
| Words (the ink) | `#1F1E1D` | `#F3F1EA` |
| Muted: a line under a name, an icon at rest | `#77746B` | `#A09D94` |
| Panel: a card, a control's well | `#F0EFED` | `#222120` |
| Border: every hairline | `#DFDFDC` | `#32312E` |

- The rail stands on the muted shade at half in the light appearance and the sidebar's in the dark. A card is a shade off the page: the muted color at 40% in the light appearance, the sidebar's in the dark (`card_ground`). A control on a card takes the muted shade.
- A color that is not in the theme file, the accent or the list's own (below) is a mistake.

### The accent

Orchid, the one color the window has of its own, and the first and default color of the list: the studio's accent at hue 318, OKLCH lightness 0.52 in the light appearance and 0.74 in the dark. Until v0.2.5 it was sapphire, a blue at hue 255, and Tabflip's icon was taken for the studio's other blue ones in the Dock. Hover is 0.02 darker in the light appearance and 0.04 lighter in the dark; active is 0.06 and 0.04 darker. A link is the hover shade in the light appearance and the base in the dark.

| | Base | Hover | Active |
|---|---|---|---|
| Light | `#845293` | `#7E4C8D` | `#724181` |
| Dark | `#C498D2` | `#D1A4DF` | `#B78BC4` |

White on the light shade is 5.8 to 1; the ink on the dark shade is 7 to 1, so what is written on the accent is white in the light appearance and the ink in the dark (`theme::paint`). Words in the accent (the name on About, a tick) are its link. The icon's orchid is a clearer one (`#d99ee7`), which stands clear of the navy. The accent is painted into both theme configs before the toolkit gets them (`theme::install`), so every appearance switch keeps it. The person's choice of accent colors the list alone: a menu bar app's one window has no need of a choice of its own.

### The list's own colors

The list is drawn over whatever is on screen, in the system's appearance, and is the one part of Tabflip not on the studio's page (`panel::colors`):

| | Light | Dark |
|---|---|---|
| Ground | `#F6F6F6` at 96% | `#1E1E20` at 95% |
| Edge | black at 10% | white at 12% |
| Words | `#1D1D1F` | `#F5F5F7` |
| The app's name, dim | the words at 50% | the words at 50% |

The selected row's color is the list's accent, the person's choice (`look::highlight`, kept in the config as `highlight`): the studio's seven, in the one order they have in every product, that of the products' names, from Tabflip's own on, or a hex color of the person's own. In the light appearance each is the accent's light shade; on the dark list it is as light as white still reads on at 4.5 to 1, and on Peach and Gold, light in both, the words are dark. A name from before the seven (Blue, Purple, Pink, Orange, Green, Graphite) is the nearest of them (`look::preset`).

| Color | Hue | Light | Dark |
|---|---|---|---|
| Orchid, the default | 318 | `#845293` | `#9960AA` |
| Peach | 38 | `#FE9B7D` | `#FFA790` |
| Periwinkle | 272 | `#5061B3` | `#5D70C3` |
| Leaf | 148 | `#46764C` | `#4C8154` |
| Rose | 0 | `#9C4A66` | `#B45777` |
| Gold | 80 | `#E3C490` | `#E4C898` |
| Teal | 208 | `#277580` | `#24818D` |

Text on the selected row is white, or the dark ink on a pale color of the person's own.

## The type

- **Every word of the window** is in the system's face. The list is the same face, so it reads as the Mac's own.
- **The name** on About is in Optima, else Avenir Next, both the Mac's own and never carried, found once at launch (`widgets::find_faces`). Optima has only regular and bold, so the regular is drawn twice half a pixel apart for a weight between (`widgets::wordmark`), at 42 points in the accent.
- **Sizes in the window**, in points: a section's name 15 semibold; a row's name 13; text in a control 12.5; a group's name 12 semibold in the muted ink; a row's line 11.5 on a line of 15 in the muted ink. Bold is 600, never 700.
- **Sizes in the list**, at Small: the window's word 13, the app's name 11. Medium and Large scale every measure by 1.25 and 1.5 (`look::Size::scale`).

## Icons in the window

- **The studio's set**, `crates/icons`, the same crate in every product: Kubai's icons, and in its hand the ones it has none of. Tabflip takes it without what files and folders wear, and draws none of its own (the standards' `docs/components.md`, The icons). `assets.rs` asks it before the toolkit, so what the toolkit draws by itself is of the set too.
- **Three tests hold it** (`assets.rs`): every icon the code names is carried, none stands still among those that move, and one name has one icon.
- **A button's icon moves once as the pointer comes to it** (`widgets::lively`). A row of the rail, a field and a row of a list stay still.
- **A language wears its flag**, a picture of the set (`icons/flags/`).
- **Every button has an icon before its word.** No button has a word and no icon.
- **A choice in the menu bar's menu has an icon**, the rail's for its section.
- **The app's own icon** in the window is drawn from the size nearest its use (the 512 for About), never one stretched.
- **A key is drawn on a cap**: small plates of one height (19 in the shortcut's field, 17 in a line of words), none narrower than that, each key in its plate's middle, a sign (⌘ ⌥ ⇧ ⌃) as an icon and a letter as a letter, both of one size. The field's is `widgets::key_caps`, a line's `widgets::key_text`, which breaks over lines as the words would. The signs as characters stood at two heights. A shortcut is handed to the window as `Shortcut`'s display ("⌃⌥ Tab") and never shown as a string.

## The app icon

One drawing in the studio's manner, so the Dock reads it as one of the studio's.

### The manner

- **The ground** is the Alkaline Software cream with orchid in it, so the Dock tells the studio's icons apart by their grounds while the drawings stay one hand. The cream is a diagonal gradient from `#fdf8ee` at the top left to `#f1e4d0` at the bottom right; each end is mixed with a clear orchid (`THEME`, `#bb61cf`), 34% at the top left and 48% at the bottom right, so the wash deepens toward the shadowed corner: `#e7c5e3` to `#d7a5d0` (`ground` in `icon.html`). The gradient is computed per pixel: a canvas gradient fill is dithered by the browser, and that noise makes the PNG about ten times larger.
- **The lines** are navy (`#2b2556`), with one amber stroke (`#ffb83e`), the same in every icon of the studio. Tabflip's carries no violet spark: beside the cards it crowded the drawing.
- **The product's color** takes the one place the subject has for a color of its own: a light, clear orchid (`#d99ee7`) fills the window that is chosen.
- **The subject** is two windows seen plainly from the front, rounded cards, the one in front up and to the right of the one behind, as the switcher moves from the window just used to the one chosen. The front one is filled with orchid and its title bar is the amber stroke; the one behind is white paper (the studio's cream read warm and out of place on the cool ground). The menu bar item is the same two cards, so the item and the icon are one drawing. Lines only, few of them, no words.
- **It keeps to the room the studio's other drawings take**: about 16 to 84 across and 20 to 80 down in the 100-unit body, lines included, centered (`PAIR` in `icon.html`). The first stack ran from 8 to 92 and read as touching the edges beside its neighbors in the Dock.
- **It is one icon everywhere.** No dark variant.

### The drawing

- `scripts/icon/icon.html` is the source: a page that draws the icon on a canvas in a 100-unit box, with proofs of every size beside it, zoomed and at true pixels, on the light and the dark menu bar. The page is the place to look at it, and the renderer runs the same page.
- **Every size is drawn on its own pixels**, never scaled down from a larger one. Below 40 px across the title bar gives way, the cards' edges land on whole pixels and the line thickens from 2.6 to 3.2 units.
- **Two bodies.** `bleed` fills the whole canvas as a square (the `.icns`, which macOS 26 masks itself; anything transparent shows as a gray border). Otherwise the body is an inset squircle with a margin and a shadow (`rgba(20, 16, 50, 0.28)`, blur 4.5% of the size, offset down 2.2%): the PNGs the window shows.
- **The menu bar's image** comes from the same page: the two cards (`PAIR`) as one black silhouette with the gap between them cut out, on a transparent square, scaled to fill it (`pairTemplate`). The system tints it, so only its alpha counts.
- **Chosen from candidates.** The page holds a `VARIANT` switch and draws every candidate with proofs. The one in use is 5, two cards. 1, a stack of three fanned up and to the right, was the icon until its two front cards, already the menu bar item, were made the icon too; 6, a hand of cards fanned from one point, and 7, the list in one window, are drawn in the same room beside it. Older ones: 2, a window lying flat with one turning on its edge as a page does, read as a laptop; 3, one window with three rows and the middle row lit read as a list, not a switch between windows; 4, the stack with the amber stroke as an arrow off the back of the stack onto the front, crowded the corner and read as a refresh sign.

### Rendering

`scripts/make-icon.sh`, on a Mac, runs `scripts/icon/render.swift`, which loads the page in a windowless `WKWebView` and writes what `exportIcon(size, bleed)` or `exportTemplate(size)` returns, once per job:

| Output | Sizes | Body |
|---|---|---|
| `assets/icon/icon-<s>.png`, for the window | 1024, 512, 256, 128, 32 | margin |
| `assets/icon/icon.icns`, an iconset through `iconutil` | 16, 32, 128, 256, 512, each at 1x and 2x | bleed |
| `assets/icons/menubar.png`, `menubar-1x.png`, the menu bar item | 36 (18 pt at 2x), 18 | template |

A change to the icon is made on the page, looked at there, rendered again, built, and the assets committed.

## The README's picture

The README opens with one moving picture (`.github/readme.gif`): what Tabflip does, played as a person does it, drawn in the hand of the studio's sites and never recorded from the screen. A recording carries one machine's fonts and whatever was open, and goes stale with every change of the window; a drawing is made again in seconds. It stands at the head of the README (`<p align="center"><img src=".github/readme.gif" alt="…" width="100%"></p>`, the alt saying what plays). Tabflip's story, under the title Switch between windows, not apps, is told by keys alone, so no pointer is drawn: a screen with two Chrome windows (Gmail, Facebook), Zed and the Finder, the app in front named in the menu bar. ⌘ held and Tab pressed shows the list, the window used before chosen on orchid; Tab moves down twice and ⇧Tab up once; letting go of ⌘ brings that window in front, its edge lit a moment. A quick ⌘Tab goes to the last window with no list, and a round given up with Esc changes nothing. At the right, the five moves, their caps pressed while their keys are down.

- **The hand.** Hairlines on warm paper (`#F3F1EA`), a window a sheet of `#F8F6F0` with an edge of `#8E8A80`, words in `#1F1E1D` and `#77746B`; each part a pale wash of its color (9%) with an edge of it, its name in its color; lines stand for words. Source Serif 4 for the name, the title and what a part is called, its italic for what something does, JetBrains Mono for a key or a short label, all from Google Fonts so every machine renders the same picture.
- **The layout.** In a 1920 by 1008 box: the icon and the name (with its kanji, where it has one) at the top left, the system at the top right in the accent, and the title under them, one line of what Tabflip is for. The stage at the left; at the right a list of what plays, a row each with its keys on caps, lit in its color while it plays and a shade darker once it has.
- **The story** is what Tabflip has now. Each move is what a person does (a click on what does it, a drag, a key), with the pointer the Mac draws, on the curves the window uses for it. For the loop the stage fades out where it ended and in as it began, so the story never runs backward.

`scripts/readme/readme.html` is the drawing: a canvas page that plays in a browser and draws any moment on its own. It keeps a script of times and works every place out from it, and exposes `ready`, `FRAMES` and `frame(i)`, which returns frame i as a PNG; nothing else in the page is named `frame`, or the two call each other. `scripts/make-readme-gif.sh` renders it on a Mac with ffmpeg: `scripts/readme/render.swift` loads the page in a windowless WebKit view and writes every frame, the icon handed in as data (`README_ICON`: drawn from a file it taints the canvas, and no frame can be read back), and ffmpeg makes the GIF with one palette for the whole loop, at 30 frames a second, 12 to 15 seconds and about 3 MB at most. `scripts/make-readme-gif.sh <dir> <first> <last>` writes frames as PNGs to look at first: a sheet of every 45th frame, each move's middle, and the loop's last and first frames side by side. Two things fading in one place stand over each other in a smudge, so one goes before the other comes.

A release that changes what the picture shows (a part, its place, its keys, how it is brought in) changes the drawing in the same pass, and the GIF is rendered again and committed with it.

## The list

The list is Tabflip itself: a small stack of rows over everything, there while the shortcut is held and gone when it is let go. It is a window of its own, opened once and put away between rounds, and never takes the keyboard (`docs/platform.md`, The list's window).

| Part | At Small |
|---|---|
| A row | 30 tall; the app's icon 16, the window's word 13, the app's name 11 at the right, dim |
| The stack | 300 wide, 6 of padding, rounded 12, a hairline edge, a soft shadow |
| The selected row | the list's accent, rounded 7 |
| Its place | centered on the screen under the pointer, lifted 8% of the screen's height; at most 70% of it tall, scrolling past that |

- Medium and Large scale every measure by the same factor, so rows, icons, text and spacing grow together; the margin kept for the shadow does not scale.
- **An app with no window here is its name alone**, in the ink the other rows' app names have, with nothing at its right: told apart, and quiet. These rows come after the windows (`docs/switcher.md`, Which row comes first).
- **A row asked to go is paler** (`ASKED`) from the letter's press until its app lets it go, which may take a while or never come (a document to save). Gone, it shrinks and fades over 200 ms while those under it rise, the highlight standing still; then the window takes the height that is left, its top where it was.
- **A list longer than its room** ends at a whole row and has the toolkit's bar, which shows as it scrolls.
- A row's label is `label::short_label`'s: a word or two for the window, the app's name after it (`docs/switcher.md`, What a row says).
- The shortcut's key moves down and ⇧ with it moves up; ` with the shortcut's modifiers moves up too. The arrows move as well. Q, H, W and M do to the chosen row what they do with ⌘ in an app (`docs/switcher.md`, The letters).
- The size the list was shown at is kept for the round, so a change in Settings takes effect from the next one.
- The pointer picks only once it has gone 8 points from where it was as the list came up, or as a key last moved the choice (`docs/switcher.md`, A round): the panel can open under a pointer at rest, and a nudge is no choice.

## The window

Settings, Tabflip's only window, built from the studio's crate (`crates/settings-panel`: the sizes, a group, a row, a list's field, a note that passes, the plan of the sections), laid out as the Mac's own settings are: a rail of sections at the left and the section's page at the right, the section's name in a band at the top level with the traffic lights, both fading in as the section changes. The window opens at 860 by 600, as every product's settings do, so the studio's windows are one size. It is never narrower, since its rows are laid out for that width, and goes down to 460 tall, where the page scrolls. Every section fits without scrolling.

| Part | Size |
|---|---|
| The rail | 190 wide; a row a section, 30 tall, an icon and a name, the chosen one on a plate |
| The page's margin | 36 at either side |
| The top band | 52 tall; the section's name 15 semibold |
| Groups | 18 apart |
| A group's name | 12 semibold in the muted ink, 6 over its card, in line with the rows' names |
| A card | rounded 12, a hairline edge in the border's color, the card's ground; rows parted by the same hairline |
| A row | at least 46 tall, 14 in at either side, 8 above and below; its name 13; its line 11.5 on 15 in the muted ink; its control at the right |
| A note beside a row's name | 11.5 in the muted ink, 10 after the name, on the name's baseline, cut to the room there with its whole words in a tooltip (`line_noted`) |
| A control | 28 tall, its text 12.5; the widest 336 (`CONTROL_W`): Reset and the shortcut's field filling the rest, the size's choice, the accent's swatches, the preview |
| A switch | 36 by 20, its knob 16; the track the switch color off and the accent on, both over a moment |
| The language's list | 128 wide, at the right of General's title; where a language leaves no room for both, under the title whole |
| A list a field drops | as wide as its field, 6 from it, rounded 12; rows 30 tall and 2 apart; nine at most, then it scrolls, a fade at the end there is more past |

- They open at General every time, unless a line of the menu bar's menu names another section: the one left was for that time. All the studio's settings do (decided December 29, 2026).
- The rail's General wears a dot in the accent while Accessibility is missing, and About while a newer Tabflip waits.
- **A word on what went wrong** (the settings could not be written, nothing opens a link) stands in the top band between the section's name and the window's right, in room that is there in every state, for eight seconds, two lines at most and the whole of it in its label (`Controller::say`).
- **What a press may change is one size in every state.** The shortcut's line keeps the lines its longest saying takes in the language in use (`note_lines`), and the two previews the room of the largest size.
- Escape puts away a list that is open, and with none open closes the window, as ⌘W does.
- A new row is made with `line` in a `group`, never laid out by hand.
- The window's top and the rail are the app's to drag by (`drag_region`); a press on a control there takes its press before the drag does.

### The sections

- **General** is three groups. Appearance: Accent (the seven swatches, discs of 22, the chosen one marked by a ring inside it), Your own color (a field for a hex code, marked when it is not a color), and Preview, a row as the list draws it at the chosen size and color. The accent is the list's alone, and stands where every product's does. App: Open at login, Show in menu bar, Swap clicks. Permissions: Accessibility (Device Control and Data Access from macOS 27, the name the system's settings give the list, `sys::device_control`), which says whether it is given and the one thing to do when it is not: Allow (the system's own question, once an app's life), or Open System Settings after that. The three are one width, 224.
- **Switcher** is one card and a preview. Shortcut: the keys on their caps in a field, Reset beside it, and a line under the row that says what the shortcut does, or what is wrong with the one pressed. Size: Small, Medium, Large on a segmented control. Ignored apps: a field that names the apps the list never has, and drops a list of those running and those ignored, each on or off at a press, the list staying open. Preview, under them, is the list itself: three rows in its measures (`panel.rs`), at the size chosen and in its colors, so a press on Size shows what it does. Customize, its name before, leads to it (`section_named`).
- **About** is the same in every product of the studio. A card holds the title card, set as a film's first one is: "Alkaline Software presents" at 14 points, the studio a link; the app's icon at 88; its name at 42 in the name's face and the accent; the version at 12.5 in the muted ink. Under the card, pills to the source (GitHub), the release's notes and the notices of what Tabflip is made with (`licenses.rs`); Tabflip has no site of its own, so there is no pill to one. Then, a little further down, the updates: a card of two rows, Updates and Check automatically, with no line under either. Updates has one button, 224 wide in every state (`UPDATE_W`): Check for updates; Checking…, pale and with no press, while a check runs; Update to x, primary, once a newer version waits; Updating…, with no press, while it downloads and installs. Beside the name stands what a check found ("Up to date." after a check the button asked for, "Could not reach GitHub." when one failed), "The update did not go through" with the reason, or, when a newer version waits and nothing else is said, a link to its release's notes; each goes after six seconds. While the update downloads and installs, its progress stands there until it is done. Nothing is fetched or installed without the press. The studio is the only name About gives.

### Controls

- **A button** is `widgets::choice_pill`, in one of two kinds (`Press`): quiet, the default, for one of several and for the way out; primary, filled with the accent, for the one thing a page waits on (Allow, Update to x). Under About's card it is the smaller pill.
- **A switch** is for on or off, at a press anywhere on it.
- **A segmented control** is for a choice among a few: a muted track, the choice on a raised plate that slides from the old choice to the new (`segmented`).
- **A list of many** (the language, the apps to leave out) drops down from a field (`menu.rs`), or up where there is more room: the window's own card, fading in and out where it stands, over a clear layer any press puts away, a second press on the field among them. It has the keyboard while it is open: the arrows, a letter for the next row that begins with it, Return or Space for the one lit, Escape to put it away, and nothing under it hears a key. The toolkit's popover has no way out but at once.
- **A field** (the hex color) sits in a wrapper that tracks the focus.
- **A hover's label** (a swatch's color name) is the toolkit's managed tooltip, which comes in and slides to the next element on the row.
- **A key** shown anywhere is on a cap.

## The menu bar

- Tabflip has `LSUIElement` in every bundle and is a regular app only while Settings are open, so the window can be found again once another app covers it (`docs/platform.md`, The menu bar and the Dock).
- **The item** is at the menu bar's right: the icon's two cards as a template image (`assets/icons/menubar.png`), 18 pt, drawn at 1x and 2x, which the system tints for the light bar, the dark one and the highlighted state.
- **A left click opens Settings** where they were left; a right click, or Control and a click, shows the menu. Swap clicks (General) swaps the two, and Show in menu bar hides the item; both change at once (`sys::status_item::set`). Opened again from Finder or Spotlight while running, Tabflip shows Settings, which is the way back with the item hidden.
- **The menu is the system's own**, never one drawn by the app: the sections in the rail's order with the rail's icons, a line before About, the updates after it, another before Quit Tabflip. The updates' line says Check for Updates…, and while a newer version waits, Update to it: either opens About, where the button is.
- **Its icons are the window's SVGs** rendered at one and two pixels a point into template images (`line_image`, by resvg), so the system tints them. An app built on the macOS 27 SDK has its menus' images hidden unless each item asks for its own (`preferredImageVisibility`).
- **The menu is named again** when the window's language changes and when a newer version is found (`Controller::name_menu`).
- **The menus at the screen's top**, there while Settings are open, are the Mac's own: Tabflip (About, Check for Updates…, Settings…, the hiding, Quit), Edit, Window and Help (`app_menus`).
- **Open at login** is the system's to keep (`SMAppService`): read from the system when the window opens or comes back, never written to the settings. The person may turn it off in Login Items.
- **Accessibility** is asked when the person presses Allow, never unasked, and the row says whether it is given and the one thing to do when it is not (`docs/platform.md`, Accessibility).

## Motion

Nothing in the window or the list appears or disappears from one frame to the next. Each pattern below is in use; a new thing takes the pattern its neighbors use, and a change that needs a new pattern writes it here.

### Timing

Every motion, in the window and in the list, is drawn off a clock of its own in `widgets.rs`, the studio's (`Glide`, `run`, `Motion::amount`), where it stands now, with a frame asked for while it moves. A `Glide` turned round part way sets off from where it is seen. gpui's `with_animation` is kept for a page coming in and a note, which have no way back; its `hover` style is not used, since it is there or not from one frame to the next (`nothing_blinks_by_the_way_it_is_written` in `widgets.rs` reads the sources for it). Everything eases with `ease_out_quint` but a color and a plate's slide, which take a cubic.

| What | ms |
|---|---|
| The list coming in, fading as it drifts 6 points down into place | 110 (`ENTER`) |
| The list going out, fading where it is over the window picked | 110 (`LEAVE`) |
| The highlight sliding from row to row, a cubic ease | 150 (`SLIDE`) |
| A row going from the list, those under it rising | 200 (`FOLD_ANIM`) |
| A hover's ground, what a press lights | 180 (`HOVER`) |
| A list over the window coming in | 140 (`MENU_IN`) |
| A list over the window going out | 110 (`MENU_OUT`) |
| A switch turning; something small that is there or is not | 200 (`FOLD_ANIM`) |
| A note beside a row's name coming and going; it stands 6 s (`NOTE_FOR`) | 400 (`NOTE_FADE`) |
| A segmented control's plate | 220 |
| A page's content and the section's name fading in | 240 (`page_in`) |
| The window fading into a new language | 260 (`LANG_FADE`) |

The list is shorter than a menu on purpose: it is under a held key, and a hand that has pressed Tab is already waiting.

### Three rules of every pattern

- **The first sight plays nothing.** The window's first draw, a switch drawn for the first time: nothing moves. A change is played once, from when it changed, so a control drawn again later does not play its change over.
- **Going is drawn from what it last showed.** The list is kept for the moment of its going and drawn once more, fading; a dropped-down list is kept and drawn once more, taking no click meanwhile.
- **The room is there before the thing.** What a press makes appear takes room the row has in every state, beside its name or in its line, so nothing grows to make room for it (A press moves nothing).

### The patterns

- **The list** fades in where it is, drifting a few points down into place, and on the way out fades over the window just picked. It is put away only after a fully clear frame has been drawn, so the next round never shows the last one's rows; a round number keeps a late put-away from hiding a newer showing.
- **The highlight** is one plate under the rows that slides from the old row to the new. A slide cut short by the next key goes on from where the plate is drawn now, never from where it was going.
- **A list over the window** (the language) fades in and out where it stands.
- **A choice that moves** (Size): one plate slides from the old to the new, placed from where each segment was drawn last, never measured on the first draw, where the chosen segment paints its own plate so nothing flashes.
- **A switch**: the knob slides as the track fills with the accent.
- **Something small that is there or is not** (a dot on the rail, Allowed in place of Allow) is asked at every draw (`Motion::amount`), which plays a change and not the first sight.
- **A note beside a row's name** fades in where it stands and, after its six seconds, fades out there (`passing`). The fade out runs its whole 400 ms from the frame that starts it, since the system wakes a timer up to a tenth of its wait late to gather wakeups. Its clock starts at its first draw and starts again at each new thing to say, so a note said while Settings were closed stands its whole time when they open.
- **Each page's content fades in** when it arrives, keyed on the page; a section's name fades with its page; the window changing its language fades into the new one.

### Frames

gpui lays out and paints the whole of a window at every frame it draws, and a hover draws it, so whatever `render` calls runs at every hover and every frame of a motion.

- **Nothing slow is asked while a frame is built.** What the system has is asked once and kept. Listing every installed face takes about 135 ms on a Mac with many fonts; About asked for it at each draw to find the name's face, and each of its frames took 120 to 280 ms. It is found once at launch now (`widgets::find_faces`), asking the system for each family by its name (`sys::has_font_family`, 1.5 ms where listing took 144 ms of launch), and a frame of About is back to one display frame. Nothing reads the disk or asks another app at a draw.
- **The list reads nothing at a frame.** What a probe set in the environment is read once (`panel::probe`); the rows are what the last look found.
- **The list's frames start when it is due.** Its window goes on screen clear at the shortcut's press, so gpui's frames are running when the list shows (`docs/platform.md`, The list's window): every slide and fade of four rounds runs at the display's rate, no frame more than 20 ms after the last at 60 Hz, the first round included.
- **A clock runs only while it has something to move.** The toolkit's notifications ticked every 50 ms for as long as a window was open, in a window that never shows one; they tick only from a notification's arrival to its going (`vendor/gpui-component/UPSTREAM.md`).
- **The main thread never waits on another app** (`docs/platform.md`, Rules). A motion runs on gpui's clock, so a held thread is a motion lost: its first frame is drawn at nothing and the next at its end.

### Left as they are, on purpose

The rows of the list changing as a fresh look replaces the remembered one (the content is the thing, and the same window stays selected); the list's size, which changes from the next round.

### Traps

- A measuring `canvas` laid over an element is `.absolute().inset_0()`; with `.size_full()` alone it stands after the element in the flow.
- gpui hears of a window's resize through an update of that window; the panel resizes itself from inside its own update, so it tells gpui itself (`window.bounds_changed`).
- gpui holds an inactive window's animations to 30 frames a second. The list is never the active window (it must not take the keyboard from the app in front), so it opts out (`inactive_frame_interval: None`): at 30 a 150 ms slide was a jump with one smeared frame.
- The highlight's slide eases out as a cubic, not the quint the window uses: over 150 ms the quint did most of the travel in its first 40, which read as a jump. The rows' inks follow the plate's coverage, so a row's words never turn white before the plate is under them.
- A border is inside the box. The list's rows are given exactly their room, so the stack's height counts its hairline edge (`EDGE`): without it the rows stood 2 points taller than their scroller, and every move to the first or last row scrolled the whole list by that much. The scroller starts each round at the top, whatever the last one left.
- `Animation::new(Duration::ZERO)` stops a debug build: gpui divides by the length. An element that animates only sometimes keeps a real length and does nothing in its closure when nothing moves.

## Languages

The window speaks English, Chinese (Simplified and Traditional, told apart by script or region), Japanese, Korean, French, German and Spanish. By default it follows the system: the first of its preferred languages Tabflip has (`i18n::pick`), else English. Only the window's words change: the list shows each window's own title and its app's own name.

- **English is the key.** A phrase is written in the code in English inside `t("…")`, or `tf("… {name} …", …)` with blanks, and `locales/words.json` holds its other languages. A sentence with links in it (About's title) is woven from its translation (`weave`), so each language puts the links where its order wants them. `cargo test -p tabflip-app` fails on a phrase asked for and not in the table, one in the table no longer asked for, a language missing, or a blank that differs from the English.
- **The language is chosen** from a list at the right of General's title: System first, then each language by its flag and letters (`i18n::CHOICES`). A choice takes at once: the words, the menu bar's menu, the app's menu, and the window fades into the new language.
- **On a Mac the choice is the app's own `AppleLanguages`** (`docs/platform.md`, Languages).
- **French and German run longest**: a control holds them by growing to its word, never by a width its English fits. Check a change in French, German and Chinese (`TABFLIP_LANG`), and a section in every language on one sheet with `scripts/languages.R` (`docs/probing.md`).

## Checking

Shoot every state a change touches, in both appearances, and look at it whole and close up (`docs/probing.md` says how to drive the list and Settings from a script). Then go round again: what is out of line, louder than it needs to be, or not consistent with its neighbors is fixed and shot again, until nothing is left to change. A page that reads well but breaks a rule here is not done.
