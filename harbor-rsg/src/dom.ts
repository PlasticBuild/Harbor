import { Parser } from "htmlparser2";

type Attributes = Record<string,string>;
export class ReaderElement {
    nodes: (ReaderElement|string)[] = [];
    constructor(readonly name: string, readonly attrs: Attributes = {}) {}
    getAttribute(key: string) {
        key=key.toLowerCase();
        return Object.prototype.hasOwnProperty.call(this.attrs,key) ? this.attrs[key] : null;
    }
    get textContent(): string {
        return this.nodes.map(n=>typeof n==="string"?n:n.textContent).join("");
    }
    set textContent(text: string) { this.nodes=[text]; }
    matches(selector: string) {
        if (selector.startsWith("#")) return this.getAttribute("id")===selector.slice(1);
        if (selector.startsWith(".")) return (this.getAttribute("class")||"").split(/\s+/).includes(selector.slice(1));
        if (/^\[[\w-]+\]$/.test(selector)) return this.getAttribute(selector.slice(1,-1))!==null;
        return this.name===selector.toLowerCase();
    }
    querySelectorAll(selector: string) {
        const out: ReaderElement[]=[];
        this.visit(el=>{if(el.matches(selector)) out.push(el);});
        return out;
    }
    querySelector(selector: string) { return this.querySelectorAll(selector)[0] ?? null; }
    visit(open: (el:ReaderElement)=>void, text?: (s:string)=>void, close?: (el:ReaderElement)=>void) {
        for (const child of this.nodes) {
            if (typeof child==="string") { text?.(child); continue; }
            open(child);
            child.visit(open,text,close);
            close?.(child);
        }
    }
}

export class ReaderDocument extends ReaderElement {
    constructor() { super("#document"); }
    getElementById(id:string) { return id ? this.querySelector("#"+id) : null; }
    get title() { return this.querySelector("title")?.textContent.trim() || ""; }
}
export class DOMParser {
    parseFromString(html:string, mime:"text/html") {
        if (mime!=="text/html" || html.length>240000) throw Error("Page limit");
        const doc=new ReaderDocument();
        const stack:ReaderElement[]=[doc];
        let count=0;
        new Parser({
            onopentag(name,attrs) {
                if (++count>6000 || stack.length>96) throw Error("Tree limit");
                const el=new ReaderElement(name,attrs);
                stack[stack.length-1].nodes.push(el);
                stack.push(el);
            },
            ontext(s) {
                if (++count>12000) throw Error("Text limit");
                stack[stack.length-1].nodes.push(s);
            },
            onclosetag() { if(stack.length>1) stack.pop(); }
        },{decodeEntities:true}).end(html);
        return doc;
    }
}

// MIME hints are optional. Do not infer a codec from a file extension.
export function videoCodec(type:string) {
    const m=/\bcodecs\s*=\s*["']?([^"';]+)/i.exec(type);
    if (!m) return "";
    for (const entry of m[1].toLowerCase().split(",")) {
        switch (entry.trim().split(".")[0]) {
            case "avc1": case "avc3": return "mpeg4 avc";
            case "hvc1": case "hev1": return "hevc";
            case "vp09": case "vp9": return "vp9";
            case "av01": return "av1";
        }
    }
    return "";
}
