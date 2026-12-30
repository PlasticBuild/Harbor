sub init()
    m.top.functionName="connectPC"
end sub

function transfer(url as string, post as boolean, payload="cast" as string) as string
    http=CreateObject("roUrlTransfer")
    port=CreateObject("roMessagePort")
    http.setMessagePort(port)
    http.setCertificatesFile("pkg:/harbor-ca.pem")
    http.enablePeerVerification(true)
    http.enableHostVerification(true)
    http.setUrl(url)
    http.addHeader("Cache-Control","no-cache")
    if post
        ok=http.asyncPostFromString(payload)
    else
        ok=http.asyncGetToString()
    end if
    if not ok then return ""
    ev=wait(9000,port)
    if type(ev)<>"roUrlEvent"
        http.asyncCancel()
        return ""
    end if
    if ev.getResponseCode()=403 then return "denied"
    if ev.getResponseCode()<>200 then return ""
    return ev.getString()
end function

sub connectPC()
    port=CreateObject("roMessagePort")
    m.top.observeField("action",port)
    host=m.top.endpoint
    registry=CreateObject("roRegistrySection","HarborTV3")
    token=""
    if m.top.pin=""
        nonce=transfer(host+"/challenge",false)
        if CreateObject("roRegex","^[0-9a-f]{32}$","").isMatch(nonce)
            secretBytes=CreateObject("roByteArray")
            secretBytes.fromAsciiString(registry.read("device"))
            body=CreateObject("roByteArray")
            body.fromAsciiString(nonce)
            mac=CreateObject("roHMAC")
            if mac.setup("sha256",secretBytes)=0
                proof=lcase(mac.process(body).toHexString())
                token=transfer(host+"/resume/"+proof,true)
            end if
        end if
    else
        pair=transfer(host+"/pair/"+m.top.pin,true)
        if CreateObject("roRegex","^[0-9a-f]{32}:[0-9a-f]{32}$","").isMatch(pair)
            token=left(pair,32)
            registry.write("device",right(pair,32))
            registry.write("ip",mid(host,9).split(":")[0])
            registry.flush()
        else if pair="denied"
            token="denied"
        end if
    end if
    m.top.pin=""
    if not CreateObject("roRegex","^[0-9a-f]{32}$","").isMatch(token)
        msg="Check Wi-Fi and host. OK retries. Star changes the address."
        if token="denied" then msg="Pairing rejected. Check the PC code. Replay pairs again."
        m.top.reply={state:"error",msg:msg}
        return
    end if
    base=host+"/"+token+"/"
    failures=0
    clock=CreateObject("roTimespan")
    clock.mark()
    first=true
    interval=500
    legacy=false
    while true
        if first or clock.totalMilliseconds()>=interval
            first=false
            state=""
            if not legacy then state=transfer(base+"sync",false)
            if state=""
                legacy=true
                state=transfer(base+"state",false)
            end if
            parts=state.split("|")
            if parts.count()=6 then state=parts[0]
            clock.mark()
            if state="error"
                m.top.reply={state:"error",msg:"Close the PC sign-in popup and check Harbor. OK retries."}
                return
            end if
            if state="" or state="denied"
                failures=failures+1
                if failures>=2
                    m.top.reply={state:"error",msg:"PC disconnected. Press OK to reconnect."}
                    return
                end if
            else
                failures=0
                msgData={state:state,base:base}
                if parts.count()=6
                    msgData.phone=parts[1]
                    msgData.eventName=parts[3]
                    msgData.position=parts[4]
                    msgData.audioFailed=parts[5]
                    interval=500
                    if parts[2]="yes" then interval=100
                end if
                m.top.reply=msgData
            end if
        end if
        ev=wait(60,port)
        if type(ev)="roSGNodeEvent"
            action=ev.getData()
            if left(action,6)="press:"
                m.top.typing=transfer(base+"press",true,mid(action,7))
            else if action="qr"
                m.top.typing=transfer(base+"qr",true)
            else if action="field"
                m.top.typing=transfer(base+"field",true)
            else if action="back"
                result=transfer(base+"back",true)
                if result="apps" or result="" or result="blocked"
                    if result<>"apps" then transfer(base+"key/home",true)
                    m.top.reply={state:"apps",base:base}
                end if
            else
                result=transfer(base+action,true)
            end if
            if action="stop"
                m.top.reply={state:"closed"}
                return
            end if
        end if
    end while
end sub
