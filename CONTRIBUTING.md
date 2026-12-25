# Helping with Fresnel

Thank you! Honest reports are worth as much as code here.

## What is supported

- KDE Plasma 6 on Wayland.
- **Arch**, fully updated. Update with `sudo pacman -Syu` first; partial upgrades aren't supported, by Arch or here.
- **Systems based on Arch** should work the same. If something only breaks there, I will try, but can't promise.
- **Fedora** works through the setup file. It is newer, so please report what you find.
- Only the newest release. Please don't report problems with packages somebody else made here; tell them first.

## Reporting a problem

Use the form. It asks for `fresnel-report.txt` (Help > Something's wrong? > Check). Read the file before you post it, because issues are public.

## Sending code

1. For anything bigger than a small fix, open an issue first, so you don't work for nothing. 1.x takes fixes only.
2. Keep one change per pull request, and say how you tested it on a real desktop.
3. Before you send it: `cargo fmt`, `cargo clippy`, `cargo test`.
4. If AI helped you, say so. That is fine here; Fresnel was built that way too. You should still understand and have tested what you send.
5. Your change comes under the MIT licence, like the rest.

What every change has to respect:

- **Leaving restores everything.** Anything Fresnel changes, `fresnel off` puts back.
- **Nothing runs unless something changed or can be seen.** No polling.
- **Nothing crowded.** One place for every setting.
- **Nothing is sent anywhere**, except the weather request.

## Being here

Be kind. Say what is wrong with the program, not with the person. I may close or remove what isn't.

This is a hobby, made in free evenings. An answer can take a few days.
