# handmade-hero-rs

Casey Muratori's handmade hero - but in Rust! Because I like hard mode.

## Things got too crazy!

I wasn't sure whether I'd actually keep watching [Casey](https://caseymuratori.com/about)'s [game programming series](https://mollyrocket.com/#handmade), but I find I am learning something new in every episode.

Things got a bit too awesome, with Casey's code accepting controller and keyboard input, then DirectSound, and I realized I couldn't just watch anymore - I needed to get coding! Being a masochist, I am following along in Rust instead of C/C++.

## About me - Why am I doing this?

I've been coding for over 20 years, so me saying I am seeing something new isn't something to balk at. To elaborate further, this isn't even my first time learning about "the game loop". I bought quite a few books on game programming back in my early days (*and never read most of them*). I recall the painful drudgery of reading an entire chapter to just spit out a black window. Then the author settles on a basic "bricks breaker" game. It was too boring - it focused too much on teaching C++, which I knew very well from college, and not enough on the gaming side of things. I kept buying books hoping one would hit the sweet spot, but I gave up on game programming after a year or two working professionally.

I started learning Rust almost 5 years ago. I did the classic *"read the entire [Rust book](https://doc.rust-lang.org/stable/book/) and then never write any code"* thing. Years later I did it again. Years later I did it again... *again*, but the 3rd time I actually tried to write some code.

Then about 6 months ago I revisited my little side project in Rust and really tried to finish it up and ended up kicking off a much more ambitious project in the process. I've knocked out some pretty substantial code in Rust at this point. But, when you work in Java every day for work, it's hard to stay motivated. Which sucks, because I find lower-level programming much more satisfying. It might relate back to my early days of working C++ and nerding out over all the dumb minutiae.

When I saw Casey getting into some real fun Windows API code, I realized I should start following along on my own. I coincidentally have also been trying to learn some CUDA programming, so had a taste of C/C++ coding again after a while. You know what? Coding in C/C++ is still annoying.

Meanwhile, Rust and its ecosystem are amazing. Someone already did the heavy lifting of exposing Win32 APIs to Rust: [windows-rs](https://github.com/microsoft/windows-rs). Does this lose some of the benefits Casey talks about in regard to keeping things simple? Sure. Am I going to have more fun this way? Absolutely. Will it be a challenge to translate what he's talking about from C to Rust? Sure. Will I end up learning more that way? Absolutely!

## What about all the game assets and stuff?

Obviously, I don't want to post anything in this repo that I am not licensed to share. This repo isn't for *you*, it's just so I don't lose any progress I make, and to help me track what I did from lesson-to-lesson. Consider [supporting Casey](https://mollyrocket.com/#handmade) - getting access to his source code and game assets is pretty cheap and probably well-worth it if you're serious.

If I get to a point where I am using his assets, I will be marking those assets in the `.gitignore`, at which point the software won't work for people just cloning the repo. I will add instruction steps for folks if that time comes. But I will say right now I am not all that interested in repeating what Casey builds verbatim and will most likely experiment with what he's doing rather than build a game clone. Again, not for *you*!

I decided to make this project public in the spirit of sharing. I don't make enough of my GitHub projects public anymore, and this one feels like it's just for fun.

## How are you writing code?

I am not Casey - I do not like emacs. I can `vi`, but I am not productive in it. At first, I was using JetBrain's [RustRover](https://www.jetbrains.com/rust/). Since then, [Zed](https://zed.dev/) went v1.0.0, so I've been trying to use that - somewhat successfully. I still do quite a lot of `cargo` on the command-line, as well as `git`, etc. I have a PowerShell script that I try to run before checking in; I have warnings turned all the way up, and the PS script lints, checks formatting, runs all tests, etc.

## Age of AI (2026-09-26)

At work, I use AI to pretty much do all my coding. The speed is addictive, but half of my job is just reading and reviewing code. It's a constant struggle to stay in control ("hands on the wheel"). This project is now my chance to keep my coding skills sharp. The goal is to use AI as little as possible, except maybe to ask general questions. I want to think through designing solutions and write all the code by hand.

## My thoughts on dynamic allocation

I understand why Casey prefers allocating memory up front in arenas. He basically implements what's known as a bump allocator at some point. In a lot of ways, the system heap allocator is not too dissimilar. The heap allocator also requests blocks of memory from the operating system and then hands them out bits at a time. The big difference is that the system allocator will request more memory for you automatically, rather than crash, when you run out of memory. Another difference is that it might waste space tracking used/free space, deal with alignment, and other things you'd probably not think about. People who work in the embedded space have no choice over the matter, most of the time. For a game that is likely going to run on a desktop with at least 4GB of RAM plus a virtual file system, it's not a big concern \[for me].

With Rust 1.100, they finally stabilized the `Allocator` specification. I started before that, so I would have basically been forced to use nightly-only features of play directly with Win32 memory management (`VirtualAlloc`). I also don't care that much: if someone is playing my game with 3,000 Chrome tabs open and an allocation fails, that's on them. Furthermore, I'm not going to jump through hoops and introduce unnecessary complexity to avoid built-in library support. I will use a `Vec` when it makes sense to use a `Vec` - a `HashMap` when it makes sense to use a `HashMap`!

For some perspective, so far, my game is running in about 50MB of RAM - that's absolutely nothing. Later, when I add assets like images, meshes, etc., I will most likely be loading those upfront, so a crash happens right away, or on a separate thread with a fallback texture and logging enabled. And that's been a trend throughout the series so far - most heavy allocations happen during initialization. Later on, allocations and deallocations are for small entities - I would wager collections stay relatively close to the same size throughout the lifetime of the application, too.

Hopefully soon, Rust will have a [panic-free alternative](https://doc.rust-lang.org/std/vec/struct.Vec.html#method.push_within_capacity) to handling out-of-memory errors. My experience as an engineer, not working on safety critical applications, is the best thing to do when out of memory is to just die - and I feel like that approach is reasonable for a video game.