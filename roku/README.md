# Harbor Reader 0.3.0 for Roku

[Download the sideload ZIP](https://github.com/PlasticBuild/Harbor-DNS/releases/download/reader-v0.3.0/Harbor-Reader-Roku-0.3.0.zip) · [Release notes](https://github.com/PlasticBuild/Harbor-DNS/releases/tag/reader-v0.3.0)

Experimental standalone BrightScript and SceneGraph reader. After installation it runs on the Roku without a PC server, phone, or Harbor DNS. Public website shortcuts open text pages. They do not launch official streaming apps.

**No Hulu or Netflix sign-in, protected playback or commercial skipping.** This is a small interpreter with a few page operations. It cannot run a modern web application. Never enter passwords, session information or private links. The player hands compatible direct HTTPS MP4 and HLS URLs to Roku. Use only media you are authorized to play. Playback depends on the Roku model, format, server and network.

## Try it

1. Follow [Roku's Developer Mode instructions](https://developer.roku.com/dev/docs/developer-setup) and use the development installer to upload the release ZIP as-is. A new sideload replaces any existing one. The GitHub-generated source archive is not the install ZIP.
2. On the first row, press OK to run **Tonight on Harbor**. A local script filters a sample catalog, sets the page title and displays two picks, Orbit and North, totaling 50 minutes. No network is needed for this demo.
3. Press Back, then Left. Choose **Inline JS** to turn off page scripts for the session. Reopen the demo to see the original HTML. The indicator counts scripts tried or skipped in the inspected portion of the page.
4. **Script lab** accepts your own short expressions. Try `[2,3,4].map(x=>x*2).join(' + ')`. The result is `4 + 6 + 8`.
5. Choose **Open address** or press Star to enter a public HTTPS address. A direct .mp4 or .m3u8 URL opens Roku's video player. Back stops the video. Web addresses open in the reader.

| Button | Action |
| --- | --- |
| Up / Down | Move one row |
| Left | Sidebar |
| Right | Return to content or advance five rows |
| OK | Select |
| Back | Cancel a request, close the sidebar, go back or exit |
| Replay | Reload a web page |
| Star | Open address |

## What runs

The interpreter handles initialized let, const and var declarations, assignments, numeric and string operations, simple arrays and object literals, strict primitive comparisons, boolean short-circuiting, ternaries, if/else with braces, for-of arrays, named functions, single-argument expression arrows, map, filter, join, array indexing, selected string and Math methods, and console.log in the lab. Use semicolons between statements.

It supports setting document.title and plain text on simple existing elements via getElementById or querySelector('#id') and textContent or innerText. Text edits cannot insert HTML, links or new scripts. Each inline script has separate variables. Failed scripts discard their edits. Script lab inputs do not edit web pages.

This is a subset with different scoping, precision, conversions and error behavior from a browser. It has no full DOM, layout engine, timers, promises, network APIs for scripts, cookies, forms, user accounts or external script execution. Unsupported scripts may fail or produce different results. Page scripts can change displayed text, so check the address independently. Inline JS is enabled by default and can be disabled from the sidebar.

## Limits and data

- Up to 2,048 characters and 300 tokens per script. Evaluation has a 1,200-step budget, bounded nesting and outputs. The reader inspects up to 12 script tags within the first 96,000 characters and attempts up to four small classic inline scripts.
- The reader requests public HTTPS pages with Roku's URL transfer API. It checks for a response exceeding 1.2 MB or 18 seconds and cancels when detected. It extracts at most 160 rows. Script, image, form and iframe resources are not loaded by the renderer.
- The included domain list omits some ad and tracking links. The count includes other unsupported links too. The filter applies to initial reader URLs, not automatic redirects, native video requests, other Roku apps or embedded advertising.
- Navigation history is in memory. Only explicitly saved bookmarks persist in the app registry, with a maximum of 12. Query-string URLs cannot be bookmarked. The network task uses a temporary page file.
- Tested with the off-device brs interpreter and BrighterScript validation. Physical hardware, player controls and live playback remain unverified.

## Development

The app directory contains the complete package source. From the roku directory with Node.js and npm available:

```sh
npm install --no-save --ignore-scripts brs@0.45.0 brighterscript@0.73.10
node tests/run.cjs
```

Zip manifest, components and source from inside app, keeping manifest at the root. Publish Roku builds under reader-v tags as prereleases to keep the Windows update channel separate.
