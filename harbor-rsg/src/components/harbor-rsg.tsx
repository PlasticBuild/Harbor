import { defineAnchorNode, FieldType, type AnchorNodeImplementation } from "@roku-sdk/rsg-ts";
import { createEffect } from "@roku-sdk/solid";
import { readPage } from "../reader";

const descriptor = {
    componentName: "HarborRsg",
    extends: "Group",
    inputFields: { request: FieldType.String("") },
    outputFields: { result: FieldType.String() }
};

const Reader: AnchorNodeImplementation<typeof descriptor> = (inputs, outputs) => {
    createEffect(() => {
        const request = inputs.request;
        if (!request) return;
        const cut = request.indexOf(":");
        const id = request.slice(0, cut);
        try {
            const payload=JSON.parse(request.slice(cut+1));
            outputs.result(JSON.stringify({ id, ...readPage(payload.html,payload.changes) }));
        } catch {
            outputs.result(JSON.stringify({ id, error: true }));
        }
    });
    return <group />;
};
export default defineAnchorNode(descriptor, Reader);
