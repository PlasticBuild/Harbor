import type { ReaderElement } from "./dom";

export type FormInfo = {type:"search"; action:string; field:string} | {type:"signin"};

// Public searches only. Never copy field values, hidden controls or page-authored prompts.
export function inspectForm(form:ReaderElement): FormInfo | null {
    const inputs=form.querySelectorAll("input");
    const action=(form.getAttribute("action") || "").trim();
    if (inputs.some(input=> /^(password|email)$/i.test((input.getAttribute("type")||"").trim()) ||
        /(?:username|password|one-time-code|email)/i.test(input.getAttribute("autocomplete")||"") ||
        /^(user(name)?|pass(word)?|login|email|otp)$/i.test(input.getAttribute("name")||"")) ||
        /(?:login|sign[-_]?in|authorize|oauth|password)/i.test(action)) return {type:"signin"};
    if ((form.getAttribute("method")||"get").trim().toLowerCase()!=="get" ||
        action.length>512 || /[?#\\\s]/.test(action) || form.querySelector("textarea") ||
        form.querySelector("select") || form.querySelector("[formaction]") || form.querySelector("[formmethod]")) return null;
    const fields=inputs.filter(i=>! /^(submit|reset|button)$/i.test(i.getAttribute("type")||""));
    if(fields.length!==1) return null;
    const i=fields[0];
    const field=i.getAttribute("name")||"";
    if(!/^(q|query|search|term|s|keyword|keywords)$/i.test(field) ||
       !/^(search|text)$/i.test(i.getAttribute("type")||"text") ||
       ["disabled","hidden","readonly","form"].some(k=>i.getAttribute(k)!==null)) return null;
    return {type:"search", action, field};
}
