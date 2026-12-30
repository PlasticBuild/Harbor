import { inspectForm, type FormInfo } from "./forms";
import { DOMParser, videoCodec } from "./dom";

type Row = { text: string; href: string; kind: string; codec?: string; form?: FormInfo };
const ignored = new Set(["head","script","style","svg","template","iframe","object","canvas"]);
const blocks = new Set(["article","main","header","footer","section","div","p","br","li","tr","hr","blockquote","figure","figcaption","nav","summary","pre"]);
const ad = /(?:^|\s)(?:advertisement|ad-slot|ad-banner|sponsored-content|adsbygoogle|advertising|sponsored)(?:\s|$)/i;

// Only emit inert text and link candidates. BrightScript validates every destination.
export function readPage(html: string, changes: {id:string;txt:string}[] = []) {
    if (html.length > 240000) throw Error("Page limit");
    const rows: Row[] = [];
    let hidden = 0, removed = 0, depth = 0, text = "", href = "", heading = false;
    let fallback = "", codec = "";
    function append(value: string) {
        if (text.length < 600 && rows.length < 160) text += value.slice(0,600-text.length);
    }
    function flush() {
        const label = (text.trim() || fallback).replace(/\s+/g," ").trim();
        if (label && rows.length < 160)
            rows.push({...(codec ? {codec} : {}),text:label.slice(0,600),href,kind:href?"link":heading?"heading":"text"});
        text = "";
        fallback = "";
    }
    const doc=new DOMParser().parseFromString(html,"text/html");
    for (const change of changes.slice(0,64)) {
        const target=doc.getElementById(change.id);
        if (target) target.textContent=change.txt.slice(0,512);
    }
    doc.visit(el=>{
            const {name,attrs:a}=el;
            if (++depth > 96) throw Error("Nesting limit");
            if (hidden) { hidden++; return; }
            if (ignored.has(name) || a.hidden !== undefined || a["aria-hidden"] === "true") { hidden=1; return; }
            if (ad.test([a.id,a.class,a["aria-label"]].join(" ")) || a["data-ad-slot"] !== undefined) {
                removed++; hidden=1; return;
            }
            if (name === "form") {
                flush();
                const form=inspectForm(el);
                if (form && rows.length<160) {
                    const text=form.type==="search" ? "Search this site" : "Sign-in requires the official app";
                    rows.push({text,href:"",kind:form.type==="search"?"link":"text",form});
                }
                hidden=1; return;
            }
            if (name === "a") {
                flush();
                if (a.href && a.href.length <= 768) href = a.href;
                fallback = a["aria-label"] || a.title || "";
            } else if (name === "img" && a.alt) append(" "+a.alt+" ");
            else if ((name === "source" || name === "video") && a.src && a.src.length <= 768 && /\.(mp4|m3u8)(?:\?|$)/i.test(a.src) && !href) {
                flush(); href=a.src;
                codec=videoCodec(a.type || "");
                append((a.title || "Play direct video") + (codec ? " (" + codec + ")" : ""));
                flush(); href=""; codec="";
            } else if (!href && /^h[1-6]$/.test(name)) { flush(); heading=true; }
            else if (!href && blocks.has(name)) flush();
            else if (name === "td" || name === "br") append(" ");
        },
        value=>{ if (!hidden) append(value); },
        ({name})=>{
            depth--;
            if (hidden) { hidden--; return; }
            if (name === "a") { flush(); href=""; }
            else if (!href && /^h[1-6]$/.test(name)) { flush(); heading=false; }
            else if (!href && blocks.has(name)) flush();
        });
    flush();
    return {rows,removed};
}
