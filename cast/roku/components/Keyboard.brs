' No text buffer. Each printable key goes directly to the focused browser field.
function typeKeys(shifted as boolean,symbols as boolean) as object
    alphabet="1234567890qwertyuiopasdfghjkl@zxcvbnm.-_"
    if shifted then alphabet=ucase(alphabet)
    if symbols then alphabet="!@#$%^&*()[]{}<>/\|~"+chr(34)+"':;,?+=`-_.1234567890"
    keys=[]
    for i=1 to 40
        keys.push(mid(alphabet,i,1))
    end for
    for each k in ["Shift","#+=","Space","@","Dot","Del","Next","Enter","Esc","Done"]
        keys.push(k)
    end for
    return keys
end function

function keyMove(keyIndex as integer,key as string) as integer
    if key="right" then return (keyIndex+1) mod 50
    if key="left" then return (keyIndex+49) mod 50
    if key="up" then return (keyIndex+40) mod 50
    if key="down" then return (keyIndex+10) mod 50
    return keyIndex
end function

sub buildKeyboard()
    m.keyboard=m.top.findNode("keyboard")
    m.waitField=false
    m.origin=m.top.findNode("origin")
    group=m.top.findNode("keycaps")
    m.caps=[]
    m.keyIndex=10
    m.shifted=false
    m.symbols=false
    for i=0 to 49
        cap=group.createChild("Rectangle")
        cap.translation=[(i mod 10)*101,int(i/10)*47]
        cap.width=94
        cap.height=41
        label=cap.createChild("Label")
        label.width=94
        label.height=41
        label.font="font:SmallBoldSystemFont"
        label.horizAlign="center"
        label.vertAlign="center"
        m.caps.push({tile:cap,caption:label})
    end for
end sub

sub paintKeys()
    m.chars=typeKeys(m.shifted,m.symbols)
    for i=0 to 49
        m.caps[i].tile.color="0x1a3548ff"
        if i>=40 then m.caps[i].tile.color="0x2b485aff"
        m.caps[i].caption.text=m.chars[i]
        m.caps[i].caption.color="0xf0f7ffff"
        if i=m.keyIndex
            m.caps[i].tile.color="0x76efceff"
            m.caps[i].caption.color="0x0b1825ff"
        end if
    end for
end sub

sub typingReply()
    if m.worker=invalid then return
    answerText=m.worker.typing
    if answerText="OK" then return
    if left(answerText,3)="qr:" and (m.mode="preview" or m.mode="watch")
        m.top.findNode("scanSite").text="Code shown on "+mid(answerText,4)
        m.top.findNode("scanHint").text="Looking for a single QR code ..."
        m.scan.visible=true
        m.count=m.count+1
        m.qrImage.uri=m.base+"qr.png?v="+m.count.toStr()
        m.qrTimer.control="start"
        return
    end if
    if m.waitField and left(answerText,5)="site:" and (m.mode="preview" or m.mode="watch")
        m.origin.text="Typing on "+mid(answerText,6)+"     /     Check this address before typing"
        m.waitField=false
        m.shifted=false
        m.symbols=false
        m.keyIndex=10
        paintKeys()
        m.keyboard.visible=true
        feedback()
        m.bar.visible=false
        m.dot.visible=false
    else
        m.waitField=false
        m.keyboard.visible=false
        showGuide()
        m.guide.text="Select a secure text field first. Press REW to try again."
    end if
end sub

function keyboardKey(key as string) as boolean
    cmd=""
    if key="OK" or key="ok" then cmd=m.chars[m.keyIndex]
    if key="back" then cmd="Done"
    if key="play" then cmd="Enter"
    if key="fastforward" then cmd="Next"
    if key="rewind" then cmd="Del"
    if key="options" then cmd="#+="
    if key="replay" then cmd="Shift"
    if cmd="Done" or cmd="Next" or cmd="Enter" or cmd="Esc"
        m.keyboard.visible=false
        if cmd="Next" then m.worker.action="key/tab"
        if cmd="Enter" then m.worker.action="key/ok"
        if cmd="Esc" then m.worker.action="key/escape"
        showGuide()
        return true
    else if cmd="Shift"
        m.shifted=not m.shifted
        m.symbols=false
    else if cmd="#+="
        m.symbols=not m.symbols
    else if cmd<>""
        if cmd="Del" then cmd=chr(8)
        if cmd="Space" then cmd=" "
        if cmd="Dot" then cmd="."
        m.worker.action="press:"+cmd
    else
        m.keyIndex=keyMove(m.keyIndex,key)
    end if
    paintKeys()
    return true
end function

sub loginChoice()
    selected=m.signin.buttonSelected
    m.signin.unobserveField("buttonSelected")
    m.signin.close=true
    m.top.setFocus(true)
    if m.worker=invalid then return
    if selected=0
        m.waitField=true
        m.worker.action="field"
    else if selected=1
        m.waitField=false
        m.worker.action="qr"
    end if
end sub

sub qrLoaded()
    if not m.scan.visible then return
    if m.qrImage.loadStatus="ready"
        m.top.findNode("scanHint").text="Check the destination on your phone before approving. OK returns to Brave."
    else if m.qrImage.loadStatus="failed"
        closeScan()
        showGuide()
        m.guide.text="No single QR found. Show the service’s QR code first, or use the keyboard."
    end if
end sub

sub closeScan()
    m.scan.visible=false
    m.qrTimer.control="stop"
    m.qrImage.uri=""
end sub
