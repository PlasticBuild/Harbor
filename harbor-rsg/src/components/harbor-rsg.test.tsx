/// <reference types="jest" />
import { render, TestAnchorNode } from "@roku-sdk/testing-library";
import HarborRsg from "./harbor-rsg";
import { readPage } from "../reader";
const Reader = TestAnchorNode(HarborRsg);
test("anchor returns the request ID and filtered rows", async () => {
    let reply = "";
    const {dispose} = await render(() => <Reader request={"7:"+JSON.stringify({html:"<p>News</p><aside class='ad-slot'>Ad</aside>"})} result={s=>{reply=s}} />);
    try {
        expect(JSON.parse(reply)).toEqual({id:"7",removed:1,rows:[{text:"News",href:"",kind:"text"}]});
    } finally { dispose(); }
});
test("media, image and entity handling",()=>{
    const {rows}=readPage('<h1>Rock &amp; Roll</h1><a href="/news"><img alt="Read"></a><video><source src="movie.mp4"></video>');
    expect(rows.map(r=>r.text)).toEqual(["Rock & Roll","Read","Play direct video"]);
    expect(rows.map(r=>r.href)).toEqual(["","/news","movie.mp4"]);
});
test("hidden, scripts, forms and nested sponsored markup",()=>{
    expect(readPage('<form>private</form><script>no()</script><p hidden>secret</p><div data-ad-slot="1"><p>ad</p></div>OK').rows.map(r=>r.text)).toEqual(["OK"]);
});
test("bounds",()=>{
    expect(()=>readPage("<div>".repeat(97))).toThrow();
    expect(()=>readPage("x".repeat(240001))).toThrow();
    expect(readPage("<p>X</p>".repeat(200)).rows.length).toBe(160);
});
