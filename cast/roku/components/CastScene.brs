sub init()
    m.top.backgroundURI=""
    for each id in ["status","welcome","player","front","spare","bar","guide","refresh","fade","watchdog"]
        m[id]=m.top.findNode(id)
    end for
    m.refresh.observeField("fire","frame")
    m.fade.observeField("fire","hideGuide")
    m.watchdog.observeField("fire","videoTimeout")
    m.player.observeField("state","videoChanged")
    m.saved=CreateObject("roRegistrySection","HarborTV3")
    m.ip=m.saved.read("ip")
    if m.ip=invalid then m.ip=""
    if not privateIP(m.ip) then m.ip=ReadAsciiFile("pkg:/host.txt").trim()
    m.mode="home"
    m.count=0
    m.pointer=false
    m.top.setFocus(true)
    m.launcher=m.top.findNode("launcher")
    m.dot=m.top.findNode("pointerMark")
    m.x=640
    m.y=360
    m.forcePair=false
    m.choice=0
    m.scan=m.top.findNode("scan")
    m.qrImage=m.top.findNode("qrImage")
    m.qrTimer=m.top.findNode("qrTimer")
    m.qrImage.observeField("loadStatus","qrLoaded")
    m.qrTimer.observeField("fire","closeScan")
    buildKeyboard()
    for each node in [m.front,m.spare,m.player,m.qrImage]
        agent=CreateObject("roHttpAgent")
        agent.setCertificatesFile("pkg:/harbor-ca.pem")
        node.setHttpAgent(agent)
    end for
    buildTiles()
    if remembered() then connect("")
end sub

function remembered() as boolean
    return privateIP(m.ip) and m.saved.exists("device") and m.saved.read("ip")=m.ip
end function

sub buildTiles()
    names=["Hulu","Netflix","Disney+","Prime Video","HBO Max","YouTube","Peacock","Paramount+","Apple TV","ESPN","Crunchyroll","Twitch","Tubi","Pluto TV","Plex","Roku Channel"]
    accents=["0x46e794ff","0xff606aff","0x65bfffff","0x50dfffff","0xc5aaffff","0xff6d6dff","0xffd379ff","0x77a5ffff","0xe1e9ffff","0xff7a76ff","0xffa05cff","0xbd94ffff","0xffdf5bff","0xf1b2ffff","0xffbd4fff","0xc995ffff"]
    root=m.top.findNode("tiles")
    m.cards=[]
    for i=0 to 15
        card=root.createChild("Rectangle")
        card.translation=[(i mod 4)*285,int(i/4)*103]
        card.width=270
        card.height=88
        strip=card.createChild("Rectangle")
        strip.width=6
        strip.height=88
        strip.color=accents[i]
        label=card.createChild("Label")
        label.translation=[20,0]
        label.width=247
        label.height=88
        label.vertAlign="center"
        label.font="font:MediumBoldSystemFont"
        label.text=names[i]
        m.cards.push({tile:card,caption:label})
    end for
    drawTiles()
end sub

sub drawTiles()
    for i=0 to 15
        m.cards[i].tile.color="0x193142ff"
        m.cards[i].caption.color="0xe6f2faff"
        if i=m.choice
            m.cards[i].tile.color="0x78efcfff"
            m.cards[i].caption.color="0x09202bff"
        end if
    end for
end sub

sub launcher()
    m.mode="tiles"
    stopDisplay()
    m.welcome.visible=false
    m.launcher.visible=true
    m.top.findNode("pc").text="PC   /   "+m.ip
    drawTiles()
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
        if m.saved.exists("device") and not m.forcePair
            connect("")
        else
            ask(true)
        end if
        return
    end if
    if not CreateObject("roRegex","^[0-9]{8}$","").isMatch(text)
        m.status.text="Enter the eight digits shown on your PC. OK to retry."
        return
    end if
    connect(text)
end sub

sub connect(text as string)
    m.forcePair=false
    m.mode="pairing"
    m.status.text="Contacting "+m.ip+" ..."
    m.worker=CreateObject("roSGNode","CastLink")
    m.worker.endpoint="https://"+m.ip+":8796"
    m.worker.pin=text
    m.worker.observeField("reply","reply")
    m.worker.observeField("typing","typingReply")
    m.worker.control="run"
end sub

sub reply()
    if m.worker=invalid then return
    data=m.worker.reply
    if data.state="error"
        resetHome(data.msg)
        return
    else if data.state="closed"
        resetHome("Disconnected. OK to reconnect. Replay to pair again.")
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
    if data.state="starting"
        m.status.text="Starting your TV session ..."
    else if m.mode="paired"
        launcher()
    end if
end sub

sub stopDisplay()
    closeScan()
    m.keyboard.visible=false
    m.waitField=false
    m.launcher.visible=false
    m.dot.visible=false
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
    m.dot.visible=m.pointer
    m.dot.translation=[m.x-9,m.y-9]
    m.guide.text=modeName+"    *  Switch view    Replay  Mouse / keys    FF  Tab    REW  Sign in    Play  Space    Back  Apps"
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
    content.HttpCertificatesFile="pkg:/harbor-ca.pem"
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
        if key="replay"
            m.forcePair=true
            ask(false)
            return true
        end if
        if key="options"
            m.forcePair=false
            ask(false)
            return true
        end if
        if key="OK" or key="ok"
            if remembered() and not m.forcePair
                connect("")
            else
                ask(privateIP(m.ip))
            end if
            return true
        end if
        return false
    end if
    if m.mode="closing" then return true
    if m.scan.visible
        if key="back" or key="OK" or key="ok" then closeScan()
        return true
    end if
    if m.keyboard.visible then return keyboardKey(key)
    if key="rewind" and (m.mode="preview" or m.mode="watch")
        if m.mode="watch" then showPreview()
        dlg=CreateObject("roSGNode","Dialog")
        dlg.title="Sign in or type"
        dlg.message="Select a field before typing. For phone approval, open the service’s own QR sign-in page first."
        dlg.buttons=["On-screen keyboard","Enlarge sign-in QR code","Cancel"]
        m.signin=dlg
        dlg.observeField("buttonSelected","loginChoice")
        m.top.dialog=dlg
        return true
    end if
    if key="back" and (m.mode="watch" or m.mode="preview")
        m.worker.action="key/home"
        launcher()
        return true
    end if
    if key="back"
        m.mode="closing"
        stopDisplay()
        m.welcome.visible=true
        m.status.text="Ending session ..."
        m.worker.action="stop"
        return true
    end if
    if m.mode="tiles"
        if key="OK" or key="ok"
            m.worker.action="key/site/"+m.choice.toStr()
            m.x=640
            m.y=360
            m.pointer=false
            showPreview()
        else
            m.choice=tileChoice(m.choice,key)
            drawTiles()
        end if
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
        if m.pointer and (left(cmd,1)="m" or cmd="click")
            if key="up" then m.y=m.y-18
            if key="down" then m.y=m.y+18
            if key="left" then m.x=m.x-18
            if key="right" then m.x=m.x+18
            if m.x<0 then m.x=0
            if m.y<0 then m.y=0
            if m.x>1279 then m.x=1279
            if m.y>719 then m.y=719
            m.dot.translation=[m.x-9,m.y-9]
            if cmd<>"click" then cmd="pointer"
            cmd=cmd+"/"+m.x.toStr()+"/"+m.y.toStr()
        end if
        if cmd<>"" then m.worker.action="key/"+cmd
    end if
    return true
end function
