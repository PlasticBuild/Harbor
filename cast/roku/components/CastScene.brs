sub init()
    m.top.backgroundURI=""
    for each id in ["status","welcome","player","front","spare","bar","guide","refresh","fade","watchdog"]
        m[id]=m.top.findNode(id)
    end for
    m.refresh.observeField("fire","frame")
    m.fade.observeField("fire","hideGuide")
    m.watchdog.observeField("fire","videoTimeout")
    m.player.observeField("state","videoChanged")
    m.saved=CreateObject("roRegistrySection","HarborCast")
    m.ip=m.saved.read("ip")
    if m.ip=invalid then m.ip=""
    m.mode="home"
    m.count=0
    m.pointer=false
    m.top.setFocus(true)
end sub

sub ask(pin as boolean)
    m.enterPin=pin
    dlg=CreateObject("roSGNode","StandardKeyboardDialog")
    if pin
        dlg.title="Eight-digit pairing code on your PC"
        dlg.buttons=["Pair","Cancel"]
        dlg.text=""
    else
        dlg.title="PC address, for example 192.168.1.20"
        dlg.buttons=["Next","Cancel"]
        dlg.text=m.ip
    end if
    m.dlg=dlg
    dlg.observeField("buttonSelected","answer")
    m.top.dialog=dlg
end sub

sub answer()
    dlg=m.dlg
    dlg.unobserveField("buttonSelected")
    text=dlg.text.trim()
    selected=dlg.buttonSelected
    dlg.text=""
    dlg.close=true
    m.top.setFocus(true)
    if selected<>0 then return
    if not m.enterPin
        if not privateIP(text)
            m.status.text="Enter a private IPv4 address without a port. OK to retry."
            return
        end if
        m.ip=text
        ask(true)
        return
    end if
    if not CreateObject("roRegex","^[0-9]{8}$","").isMatch(text)
        m.status.text="Enter the eight digits shown on your PC. OK to retry."
        return
    end if
    m.mode="pairing"
    m.status.text="Contacting "+m.ip+" ..."
    m.worker=CreateObject("roSGNode","CastLink")
    m.worker.endpoint="http://"+m.ip+":8796"
    m.worker.pin=text
    m.worker.observeField("reply","reply")
    m.worker.control="run"
end sub

sub reply()
    if m.worker=invalid then return
    data=m.worker.reply
    if data.state="error"
        resetHome(data.msg)
        return
    else if data.state="closed"
        resetHome("Disconnected. OK to pair again.")
        return
    end if
    if m.mode="closing" then return
    if m.mode="pairing"
        m.saved.write("ip",m.ip)
        m.saved.flush()
        m.mode="paired"
    end if
    m.base=data.base
    m.ready=(data.state="live")
    if data.state="wait"
        m.status.text="Paired. Press F8 in the browser on your PC to share."
    else if data.state="starting"
        m.status.text="Preparing the first frame ..."
    else if m.mode="paired"
        m.welcome.visible=false
        showPreview()
    end if
end sub

sub stopDisplay()
    m.refresh.control="stop"
    m.watchdog.control="stop"
    m.fade.control="stop"
    m.bar.visible=false
    m.player.visible=false
    m.player.control="stop"
    m.player.content=invalid
    m.front.visible=false
    m.spare.visible=false
    m.front.uri=""
    m.spare.uri=""
end sub

sub resetHome(msg as string)
    m.mode="home"
    stopDisplay()
    if m.worker<>invalid then m.worker.unobserveField("reply")
    m.worker=invalid
    m.base=""
    m.pointer=false
    m.welcome.visible=true
    m.status.text=msg
    m.top.setFocus(true)
end sub

sub showGuide()
    modeName="Keys"
    if m.pointer then modeName="Mouse"
    m.guide.text=modeName+"    *  Switch view    Replay  Mouse / keys    FF  Tab    REW  Esc    Play  Space    Back  End"
    m.bar.visible=true
    m.fade.control="stop"
    m.fade.control="start"
end sub

sub hideGuide()
    m.bar.visible=false
end sub

sub showPreview()
    m.mode="preview"
    stopDisplay()
    m.refresh.control="start"
    frame()
    showGuide()
end sub

sub frame()
    if m.mode<>"preview" then return
    if m.spare.loadStatus="loading" then return
    if m.spare.loadStatus="ready" and m.spare.uri<>""
        m.spare.visible=true
        m.front.visible=false
        tmp=m.front
        m.front=m.spare
        m.spare=tmp
    end if
    m.count=m.count+1
    m.spare.uri=m.base+"preview.jpg?v="+m.count.toStr()
end sub

sub watch()
    if not m.ready
        showGuide()
        m.guide.text="Live video is warming up. Press * again in a few seconds."
        return
    end if
    stopDisplay()
    m.mode="watch"
    content=CreateObject("roSGNode","ContentNode")
    content.url=m.base+"live.m3u8"
    content.streamFormat="hls"
    content.live=true
    content.title="Harbor Cast"
    m.player.content=content
    m.player.visible=true
    m.player.control="play"
    m.watchdog.control="start"
    m.top.setFocus(true)
    showGuide()
end sub

sub videoChanged()
    if m.mode<>"watch" then return
    if m.player.state="playing"
        m.watchdog.control="stop"
    else if m.player.state="error" or m.player.state="finished"
        videoTimeout()
    end if
end sub

sub videoTimeout()
    if m.mode<>"watch" then return
    showPreview()
    m.guide.text="Video unavailable. Back in preview. Press * to retry."
end sub

function onKeyEvent(key as string,press as boolean) as boolean
    if not press then return false
    if m.mode="home"
        if key="OK" or key="ok"
            ask(false)
            return true
        end if
        return false
    end if
    if m.mode="closing" then return true
    if key="back"
        m.mode="closing"
        stopDisplay()
        m.welcome.visible=true
        m.status.text="Ending session ..."
        m.worker.action="stop"
        return true
    end if
    if m.mode<>"watch" and m.mode<>"preview" then return true
    if key="options"
        if m.mode="watch"
            showPreview()
        else
            watch()
        end if
    else if key="replay"
        m.pointer=not m.pointer
        showGuide()
    else
        cmd=actionFor(key,m.pointer)
        if cmd<>"" then m.worker.action="key/"+cmd
    end if
    return true
end function
