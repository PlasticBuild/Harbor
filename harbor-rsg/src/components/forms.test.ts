/// <reference types="jest" />
import { readPage } from "../reader";
test("simple public search has only an action and a field name",()=>{
    const {rows}=readPage('<form action="/find"><input name=q type=search value="ignored"><button>submit</button></form>');
    expect(rows).toEqual([{kind:"link",href:"",text:"Search this site",form:{type:"search",action:"/find",field:"q"}}]);
});
test("login fields never produce a prompt or copy values",()=>{
    for(const input of ['type=password','type=email','autocomplete=username','name=otp']){
        const {rows}=readPage('<form><input name=q><input '+input+' value="not-rendered"></form>');
        expect(rows[0].form).toEqual({type:"signin"});
        expect(JSON.stringify(rows)).not.toContain("not-rendered");
        expect(rows[0].href).toBe("");
    }
});
test("no hidden submissions, redirects via buttons or POST searches",()=>{
    for(const html of ['<form method="post"><input name=q></form>','<form><input name=q><input type=hidden></form>','<form><input name=q><button formaction="/other"></button></form>','<form hidden><input name=q></form>','<form><input name="q&amp;bad"></form>']){
        expect(readPage(html).rows).toEqual([]);
    }
});
