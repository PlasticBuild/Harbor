/// <reference types="jest" />
import { DOMParser,videoCodec } from "../dom";
import { readPage } from "../reader";
test("nested DOM, attributes and text changes",()=>{
    const doc=new DOMParser().parseFromString("<title> Today </title><section><p id='item' class='red blue'>One <i>two</i></p><p>Three</p></section>","text/html");
    expect(doc.title).toBe("Today");
    const item=doc.getElementById("item")!;
    expect(doc.querySelector(".blue")).toBe(item);
    expect(doc.querySelector("[id]")?.getAttribute("CLASS")).toBe("red blue");
    expect(doc.querySelectorAll("p")).toHaveLength(2);
    expect(doc.querySelector("#missing")).toBeNull();
    expect(item.textContent).toBe("One two");
    item.textContent="New";
    expect(doc.querySelector("section")?.textContent).toBe("NewThree");
});
test("script edits are text only and ad sections remain hidden",()=>{
    const txt="<a href='/bad'>Go</a>";
    const result=readPage("<p id='x'><i>old</i></p><div class='ad-slot' id='promo'>Ad</div>",[{id:"x",txt},{id:"promo",txt:"Hidden"}]);
    expect(result).toEqual({removed:1, rows:[{text:txt,href:"",kind:"text"}]});
});
test("decoder hints are scoped to their declared source",()=>{
    const {rows}=readPage(`<video><source src="a.mp4" type='video/mp4; codecs="avc1.42E01E, mp4a.40.2"'><source src="b.mp4"></video>`);
    expect(rows[0].codec).toBe("mpeg4 avc");
    expect(rows[1].codec).toBeUndefined();
    expect(videoCodec("video/mp4")).toBe("");
    expect(videoCodec("video/mp4; codecs=hvc1.1.6")).toBe("hevc");
    expect(videoCodec("video/mp4; codecs=unknown")).toBe("");
});
test("excessive nodes fail before rendering",()=>{
    expect(()=>readPage("<br>".repeat(6001))).toThrow();
});
