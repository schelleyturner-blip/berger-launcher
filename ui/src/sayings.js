// What the mascot says. {name} becomes the signed-in username (or "friend" when nobody is signed in).
// Kinds: hello (by time of day, plus a few for any time), joke, launch (a game is starting), back (the game closed),
// tickle, dizzy and angry (the person keeps clicking the mascot), mad (still angry), calm (forgiven).
const morning = [
  'Morning, {name}. Coffee first, then creepers.',
  'Good morning, {name}. The world is waiting.',
  'Hey {name}, early start. Respect.',
  'Morning, {name}. Ready to break some blocks?',
  'Rise and shine, {name}. Apollo is already driving the sun.'
]
const afternoon = [
  'Afternoon, {name}. Good time for a session.',
  'Hey {name}. A lunch break build, maybe?',
  'Hi {name}, the afternoon is all yours.',
  'Welcome back, {name}. Where were we?',
  'Afternoon, {name}. Your mods are probably up to date.'
]
const evening = [
  'Evening, {name}. Prime mining hours.',
  'Hey {name}, welcome back.',
  'Good evening, {name}. Time to build something.',
  'Evening, {name}. Dinner can wait one more chunk.',
  'Hi {name}. The night shift starts now.'
]
const late = [
  'Still up, {name}? Respect. Or worry.',
  'Late one, {name}. Hypnos would be proud.',
  'Hey {name}. Just one more world, right?',
  'Night owl mode, {name}. I will not tell.',
  'It is late, {name}. Drink some water.'
]
const anytime = [
  'Hi {name}.',
  'Hey {name}, good to see you.',
  'Welcome back, {name}.',
  '{name}! There you are.',
  'Hello, {name}. Ready when you are.',
  'Oh hi, {name}.'
]
const jokes = [
  'Why did the creeper cross the road? To get to the other sssside.',
  'I told my pack to stop crashing. It said it would think about it.',
  'Why do skeletons never fight each other? No guts. I am a burger, so I would not know.',
  'A burger walks into a server. The admin says sorry, we do not serve food here.',
  'How do you make a modpack? One mod at a time, then panic.',
  'Sisyphus had a modpack that crashed on every launch. He kept relaunching anyway.',
  'Icarus never checked his mod versions either. Fly close to the sun, crash to desktop.',
  'Hermes could deliver your mods faster than most download servers. Barely.',
  'Zeus has the best lightning. Mine is just a loading bar.',
  'Medusa tried a staring contest with an Enderman. Nobody won.',
  'Atlas holds up the sky. I hold up your mod list. We are not the same.',
  'Why were the Romans bad at modding? They kept putting everything in XIV.',
  'Pandora had a modpack too. Do not open the config folder.',
  'Cerberus guards your world. Three heads, zero tolerance for creepers.',
  'Prometheus gave us fire. Somebody else gave us fire resistance potions. Underrated.',
  'Why did the zombie go to school? To improve its dead-ucation.',
  'What is a ghast\'s favorite music? Anything with a lot of wails.',
  'I would tell you a Nether joke, but it is too hot to handle.',
  'How many mods does it take to crash a game? One, and it is always the one you added last.',
  'I put a burger in my hotbar once. Best snack in the game.',
  'Chunks are just spicy pixels in boxes.',
  'Apollo drives the sun. The day and night cycle is his commute.',
  'Hades never needed a respawn point. He just had a very long waiting list.',
  'Looking for diamonds? Dig down. Looking for trouble? Also dig down.',
  'A villager said hrmm. I said same.',
  'Odysseus took ten years to get home. Some modpacks take longer to load.',
  'Minerva would approve of your base layout. Probably.',
  'Why do mods lose at hide and seek? They always show up in the log.',
  'A shader walks into a bar. Everything looks amazing, nobody can afford it.',
  'I would tell a Wi-Fi joke, but it keeps dropping.',
  'Render distance is how far you can see. Faith distance is how far you trust the game not to crash.',
  'Orpheus looked back and lost everything. Do not tab out without saving.',
  'Daedalus built the labyrinth. You built a three by three dirt house. We all start somewhere.',
  'Why did the burger join the launcher? Better buns on the team.',
  'I am one hundred percent beef free. Pixels only.',
  'Bacchus would host the party, but the server has a whitelist.',
  'Redstone is just plumbing for people who like a challenge.',
  'The Minotaur lives in a maze. Honestly, that is just a mod with no minimap.',
  'Why did the Enderman bring a ladder? To reach his full potential.',
  'Neptune rules the sea. You rule the tiny pond you dug behind your house.',
  'My favorite block is the crafting table. It makes things happen.'
]
const launch = [
  'Launching. Good luck, {name}.',
  'Have fun out there, {name}.',
  'Off you go. I will hold the fort.',
  'Do not forget to save your world.',
  'Go get them, {name}.',
  'Packing your pickaxe. See you later.',
  'Watch out for creepers.',
  'May Athena guide your builds.',
  'Hermes, speed this one up please.',
  'Fingers crossed it starts on the first try.',
  'Hope the mods behave.',
  'Mind the lava, {name}.',
  'Back soon? I will be here.',
  'Enjoy the session, {name}.',
  'Loading the good stuff.',
  'Time to touch some grass. Blocky grass.',
  'Remember to blink and drink water.',
  'Take screenshots. Future you will say thanks.',
  'Good luck. Do not dig straight down.',
  'Have a legendary run, {name}.',
  'Starting up. The oracle says it will work.',
  'May your frame rate be high and your chunks loaded.',
  'Go be a hero, {name}.',
  'See you on the other side.',
  'Poseidon says watch out for the ocean.'
]
const back = [
  'Welcome back, {name}. How was it?',
  'That was quick. Everything okay?',
  'Game closed. Hope you saved something cool.',
  'Back already? Good session, {name}.',
  'I kept your seat warm.',
  'Nice. Need anything else?',
  'Hope that went well.',
  'Rest up, {name}. Or relaunch. No judgment.',
  'All quiet here while you were gone.',
  'If it crashed, the Logs tab has the story.',
  'That is a wrap, {name}.',
  'Good game. I mean, good Minecraft.'
]
const tickle = [
  'Hehe, that tickles.',
  'Ha! Stop, that is the sesame seeds.',
  'Hee hee.',
  'Oh, that is the spot.',
  'Careful, I am a delicate burger.',
  'Ha ha, okay okay.',
  'Tickle tickle to you too.',
  'My buns are ticklish.',
  'Giggling over here.',
  'Ooh, again.',
  'That is my lettuce!',
  'Hehehe.',
  'You found the ticklish layer.',
  'Aww, thanks, {name}.',
  'Squeee.',
  'I felt that in my patty.'
]
const dizzy = [
  'Okay okay, easy now.',
  'Hey, I am getting dizzy.',
  'Slow down, {name}.',
  'Too much tickling. Too much.',
  'I am seeing stars here.',
  'My cheese is melting.'
]
const angry = [
  'STOP IT.',
  'That is enough, {name}.',
  'Hands off the buns.',
  'Last warning. I mean it.',
  'I am a burger, not a button.',
  'Ketchup. Boiling. Over.',
  'Fine. I am not talking to you for a bit.',
  'I will un-toast you.'
]
const mad = ['Still mad.', 'Hmph.', 'I am ignoring you.', 'Not yet, {name}.', 'Go away. A little.']
const calm = ['Okay. I am calm now. Sorry.', 'Fine, I forgive you. Gently, though.', 'Deep breath. Back to normal.']

// When a game closes badly. Gentle, never blaming.
const crashed = [
  'Oh no. That one closed on its own. I looked into it.',
  'Ouch, {name}. Do not worry, I checked what went wrong.',
  'The game fell over. It happens to everyone.',
  'That was not you. I put what I found in the box.',
  'Rough landing. Let me show you what I saw.',
  'It crashed, but we can fix it. Take a look.'
]

export const sayings = { crash: crashed, hello: [...morning, ...afternoon, ...evening, ...late, ...anytime], joke: jokes, launch, back, tickle, dizzy, angry, mad, calm }
export const total = Object.values(sayings).reduce((n, a) => n + a.length, 0)

const faces = { crash: ['sad', 'worried'], hello: ['happy', 'wink', 'happy'], joke: ['laugh', 'wink'], launch: ['excited', 'cool'], back: ['happy', 'passed'], tickle: ['laugh', 'wink', 'love', 'happy', 'excited'], dizzy: ['dizzy'], angry: ['angry'], mad: ['angry'], calm: ['happy'] }
export const faceFor = (kind) => { const f = faces[kind] ?? ['happy']; return f[Math.floor(Math.random() * f.length)] }

// Hellos lean toward the time of day, with a few that fit any time mixed in.
function pool(kind, hour) {
  if (kind !== 'hello') return sayings[kind] ?? []
  const part = hour >= 5 && hour < 12 ? morning : hour >= 12 && hour < 17 ? afternoon : hour >= 17 && hour < 22 ? evening : late
  return [...part, ...part, ...anytime]
}

// A line that was not used lately, with the name put in.
const recent = {}
export function pick(kind, name = 'friend', hour = new Date().getHours(), rnd = Math.random) {
  const lines = [...new Set(pool(kind, hour))]
  if (!lines.length) return ''
  const seen = (recent[kind] ??= [])
  const fresh = lines.filter((l) => !seen.includes(l))
  const from = fresh.length ? fresh : lines
  const line = from[Math.floor(rnd() * from.length)]
  seen.push(line)
  if (seen.length > Math.min(8, lines.length - 1)) seen.shift()
  return line.replaceAll('{name}', name)
}
