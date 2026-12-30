function tileChoice(index as integer,key as string) as integer
    if key="right" then return (index+1) mod 16
    if key="left" then return (index+15) mod 16
    if key="up" then return (index+12) mod 16
    if key="down" then return (index+4) mod 16
    return index
end function

function privateIP(ip as string) as boolean
    if not CreateObject("roRegex","^[0-9]{1,3}([.][0-9]{1,3}){3}$","").isMatch(ip) then return false
    parts=ip.split(".")
    for each part in parts
        if part.toInt()>255 or part.toInt().toStr()<>part then return false
    end for
    return parts[0]="10" or (parts[0]="192" and parts[1]="168") or (parts[0]="172" and parts[1].toInt()>=16 and parts[1].toInt()<=31)
end function

function actionFor(key as string, pointer as boolean) as string
    if key="fastforward" then return "tab"
    if key="rewind" then return "escape"
    if key="play" then return "play"
    if key="OK" or key="ok"
        if pointer then return "click"
        return "ok"
    end if
    if key="up" or key="down" or key="left" or key="right"
        if pointer then return "m"+key
        return key
    end if
    return ""
end function
