// Copyright (c) 2026 Roku, Inc.
// SPDX-License-Identifier: MIT

import "./compiled-components/BaseAppScene.xml";

import { enableExceptionTagging, main, registerAnchorNode } from "@roku-sdk/rsg-ts";

import HarborRsg from "./components/harbor-rsg";

main(() => {
    enableExceptionTagging();
    console.log("Registering HarborRsg");
    registerAnchorNode(HarborRsg);
});
