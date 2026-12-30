sub init()
    m.top.functionName="connectPC"
end sub

function transfer(url as string, post as boolean) as string
    http=CreateObject("roUrlTransfer")
    port=CreateObject("roMessagePort")
    http.setMessagePort(port)
    http.setUrl(url)
    http.addHeader("Cache-Control","no-cache")
    if post
        ok=http.asyncPostFromString("cast")
    else
        ok=http.asyncGetToString()
    end if
    if not ok then return ""
    ev=wait(3000,port)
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
    token=transfer(host+"/pair/"+m.top.pin,true)
    m.top.pin=""
    if not CreateObject("roRegex","^[0-9a-f]{32}$","").isMatch(token)
        msg="Cannot reach PC. Check Wi-Fi, address and firewall."
        if token="denied" then msg="Pairing rejected. Check the code or restart the host."
        m.top.reply={state:"error",msg:msg}
        return
    end if
    base=host+"/"+token+"/"
    failures=0
    clock=CreateObject("roTimespan")
    clock.mark()
    first=true
    while true
        if first or clock.totalMilliseconds()>=1200
            first=false
            state=transfer(base+"state",false)
            clock.mark()
            if state="" or state="denied"
                failures=failures+1
                if failures>=2
                    m.top.reply={state:"error",msg:"PC disconnected. Restart the host to pair again."}
                    return
                end if
            else
                failures=0
                m.top.reply={state:state,base:base}
            end if
        end if
        ev=wait(150,port)
        if type(ev)="roSGNodeEvent"
            action=ev.getData()
            result=transfer(base+action,true)
            if action="stop"
                m.top.reply={state:"closed"}
                return
            end if
        end if
    end while
end sub
