# Harbor Reader 0.6.0 • RSG 2 preview

A standalone public-page reader for Roku OS 16.0 or newer. No PC server runs during use. This is an experimental sideload, tested on a development computer only.

**Streaming limits**  Hulu, Netflix and similar shortcuts request their public web pages. They do not open the official apps or support streaming sign-in. Do not enter passwords or private URLs. No full browser DOM, account cookies, protected video, or in-stream commercial removal. This app has no effect on other apps.

## Try it

1. Check Settings → System → About for Roku OS 16.0 or newer. Follow [Roku's developer setup](https://developer.roku.com/dev/docs/developer-setup). Installing a preview replaces the currently sideloaded app. Keep a copy of the previous package if needed.
2. Download [Harbor-Reader-RSG-0.6.0.zip](https://github.com/PlasticBuild/Harbor-DNS/releases/download/reader-v0.6.0/Harbor-Reader-RSG-0.6.0.zip) and upload it intact in the developer installer. The ZIP is assembled from the SDK build with 7-Zip. Device acceptance has not been verified. The [previous preview](https://github.com/PlasticBuild/Harbor-DNS/releases/tag/reader-v0.5.0) remains available.
3. Press OK on the first row. The local Weekend guide should show Tonight: Orbit & North after a nested text update, two ad sections hidden and a Visit Example link. Press Back to return. The second row runs the older JavaScript demo.
4. Press * for an HTTPS address, Left for bookmarks and script settings, Replay to reload. Direct compatible unprotected HTTPS MP4 or HLS links open Roku's native player. Only play media you have permission to access.

## Cookie sessions and forms

Press Left and select Cookies to opt in, then reload with Replay. Cookies start off. A background worker reuses a native Roku HTTP transfer for consecutive page requests to one hostname. Changing the requested host clears the old cache. Toggling off or cancelling a download ends the worker. Cookies are not saved to the registry or passed to scripts or the video player. Native redirects are handled by Roku. This is not a full browser cookie policy. Going Back can still show earlier pages.

Select Search this site on supported pages to type a public search with the remote. Only simple HTTPS GET searches with one recognized query field and a same-host destination are supported. Terms appear in the URL, history and any bookmark you create. Avoid personal information. Pages with hidden fields, complex forms or JavaScript submissions may not work.

The offline demo includes a password form that becomes a sign-in notice. No password field or credential submission is provided. Provider authentication, subscription checks, protected playback and in-stream ad removal remain unsupported. Use the official app for account access.

Hardware checks still needed include cookie retention and clearing on a test site, URL encoding with the Roku keyboard, video playback and installation.

## How it works

The SDK runs bundled TypeScript on Hermes. An anchor node parses HTML with htmlparser2. It handles nested text, headings, image descriptions, labeled links, direct media sources and a short list of ad markers. These markers can miss ads or hide legitimate sections. The count measures elements hidden after downloading the page, not bandwidth saved.

The TypeScript DOM subset supports HTML parsing, title, ID lookup, simple tag, class, ID and attribute-presence selectors, attribute reads and textContent. Harbor applies up to 64 text changes from its limited BrightScript interpreter as plain text. The APIs are internal to the reader. Downloaded JavaScript is never executed by Hermes. HTML over 240,000 characters, excessive nesting or node counts and parser failures use the earlier text reader. That fallback does not apply the new element filter. Disable inline JS from the sidebar to skip script edits. Link filtering is limited to initial addresses. Redirects and player requests are outside it.

## Playback checks

When a selected MP4 source declares a recognized codec, Harbor asks Roku CanDecodeVideo before playback. A negative response skips that source. Missing hints and HLS links go straight to the player. This cannot verify profile, frame rate, resolution, audio, or the actual file. A startup timeout returns to the reader after 25 seconds. Slow networks can trigger it too. No software decoder is bundled.

## Build on Windows

Use Node 24, pnpm 11, PowerShell 7 and 7-Zip on PATH. From this directory run the following commands.

```powershell
pnpm install --frozen-lockfile
pnpm exec jest --runInBand
./build.ps1
```

The build uses Roku SDK 2.20.0. If the SDK fails to quote a path containing spaces, the script invokes the same bundled Hermes compiler directly. Output goes to dist-build. The checked-in tests also support the [BrightScript test dependencies](../roku/README.md) via NODE_PATH. Run `node tests/run.cjs` after building. Set READER_APP to an extracted package directory to test that copy.

The SDK template and its artwork are from Roku. See LICENSE and NOTICES.txt for credits.
