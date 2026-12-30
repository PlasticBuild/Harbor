function rx(pattern as string) as object
    return CreateObject("roRegex",pattern,"i")
end function

function cleanText(s as string) as string
    s=s.replace("&amp;","&").replace("&lt;","<").replace("&gt;",">").replace("&quot;",chr(34))
    s=s.replace("&#39;","'").replace("&#x27;","'").replace("&nbsp;"," ").replace("&rsquo;","'").replace("&mdash;"," - ")
    return rx("\s+").replaceAll(s," ").trim()
end function

function webHost(url as string) as string
    a=rx("^https://([a-z0-9.-]+)([/?#]|$)").match(url)
    if a.count()<2 then return ""
    return lcase(a[1])
end function

function webAllowed(host as string) as boolean
    if len(host)>253 or not rx("^[a-z0-9-]+(\.[a-z0-9-]+)*\.[a-z]{2,63}$").isMatch(host) then return false
    for each entry in ["localhost","local","internal","lan","home","invalid","test","doubleclick.net","googlesyndication.com","googleadservices.com","google-analytics.com","googletagmanager.com","ads.roku.com","ads.hulu.com","adnxs.com","amazon-adsystem.com","ads.yahoo.com","taboola.com","outbrain.com","scorecardresearch.com","criteo.net","pubmatic.com"]
        if host=entry or right(host,len(entry)+1)="."+entry then return false
    end for
    return true
end function

function address(raw as string, base as string) as string
    s=raw.trim().replace("&amp;","&")
    if len(s)>768 or s="" or left(s,1)="#" then return ""
    if rx("[\s\\<>]").isMatch(s) or instr(1,s,chr(34))>0 then return ""
    frag=instr(1,s,"#")
    if frag>0 then s=left(s,frag-1)
    if left(s,2)="//" then s="https:"+s
    if lcase(left(s,8))<>"https://"
        if rx("^[a-z][a-z0-9.+-]*:").isMatch(s) then return ""
        if base=""
            s="https://"+s
        else
            root="https://"+webHost(base)
            plain=base.split("?")[0]
            if left(s,1)="/"
                s=root+s
            else if left(s,1)="?"
                s=plain+s
            else
                if len(plain)<=len(root) then plain=root+"/"
                s=rx("[^/]*$").replace(plain,"")+s
            end if
        end if
    end if
    host=webHost(s)
    if not webAllowed(host) then return ""
    path=mid(s,9+len(host))
    if left(path,1)="?" then path="/"+path
    suffix=""
    at=instr(1,path,"?")
    if at>0
        suffix=mid(path,at)
        path=left(path,at-1)
    end if
    segments=[]
    for each part in path.split("/")
        if part=".."
            if segments.count()>0 then segments.pop()
        else if part<>"" and part<>"."
            segments.push(part)
        end if
    end for
    pathOut="/"+segments.join("/")
    if right(path,1)="/" and pathOut<>"/" then pathOut=pathOut+"/"
    return "https://"+host+pathOut+suffix
end function

function searchURL(target as string,field as string,escaped as string) as string
    if not rx("^(q|query|search|term|s|keyword|keywords)$").isMatch(field) then return ""
    if not rx("^([a-z0-9._~-]|%[0-9a-f]{2})+$").isMatch(escaped) then return ""
    return address(target+"?"+field+"="+escaped,"")
end function

function searchAction(raw as string,base as string) as string
    if webHost(base)="" then return ""
    if raw="" then raw=base.split("?")[0]
    target=address(raw,base)
    if target="" or webHost(target)<>webHost(base) then return ""
    if instr(1,target,"?")>0 or mediaKind(target)<>"" then return ""
    return target
end function

function mediaKind(url as string) as string
    if webHost(url)="" then return ""
    path=lcase(url.split("?")[0])
    if right(path,4)=".mp4" then return "mp4"
    if right(path,5)=".m3u8" then return "hls"
    return ""
end function

function newPage(title as string,url as string) as object
    return {title:title,url:url,rows:[],removed:0,cursor:0}
end function

sub addLine(pg as object,txt as string,link as string,kind as string)
    txt=cleanText(txt)
    if txt="" then return
    while txt<>"" and pg.rows.count()<160
        n=len(txt)
        if n>52
            n=52
            while n>25 and mid(txt,n,1)<>" "
                n=n-1
            end while
            if n=25 then n=52
        end if
        pg.rows.push({label:left(txt,n),url:link,kind:kind})
        txt=mid(txt,n+1).trim()
    end while
end sub

' Only small inline classic scripts can affect a page. No markup injection:
' a successful script contributes plain-text edits to existing leaf nodes.
function jsPage(html as string,title as string) as object
    data={title:title,applied:0,skipped:0,writes:[]}
    headRx=rx("<script\b([^>]*)>")
    endRx=rx("</script\s*>")
    external=rx("\ssrc\s*=")
    mimeRx=rx("\stype\s*=")
    classic=rx("\stype\s*=\s*['""]?(text|application)/javascript['""]?(\s|$)")
    rest=left(html,96000)
    work=0
    for i=1 to 12
        head=headRx.match(rest)
        if head.count()=0 then exit for
        rest=mid(rest,instr(1,rest,head[0])+len(head[0]))
        tail=endRx.match(rest)
        if tail.count()=0 then exit for
        n=instr(1,rest,tail[0])-1
        attrs=head[0]
        src=left(rest,n)
        rest=mid(rest,n+1+len(tail[0]))
        if external.isMatch(attrs) or (mimeRx.isMatch(attrs) and not classic.isMatch(attrs)) or n>2048 or n=0 or work>=4
            data.skipped=data.skipped+1
        else
            work=work+1
            res=jsRun(src,data.title)
            if res.err=""
                data.applied=data.applied+1
                data.title=res.title
                for each change in res.writes
                    data.writes.push(change)
                end for
            else
                data.skipped=data.skipped+1
            end if
        end if
    end for
    return data
end function

function demoSource() as string
    src="<head><title>Static catalog</title></head><h1 id='headline'>Original text</h1>"
    src=src+"<p id='list'>Waiting for JavaScript</p><p id='total'>No selection</p>"
    src=src+"<script>const shows=[{name:'Orbit',mins:22},{name:'Dunes',mins:51},{name:'North',mins:28}];"
    src=src+"const picks=shows.filter(s => s.mins < 30); let t=0; for (const show of picks) { t += show.mins; }"
    src=src+"document.title='Tonight on Harbor';document.querySelector('#headline').textContent='Short picks';"
    src=src+"document.getElementById('list').textContent=picks.map(s => s.name).join(' + ');"
    src=src+"document.getElementById('total').textContent=picks.length+' titles / '+t+' minutes';</script>"
    return src+"<p>This offline catalog was built by an inline script.</p><a href='https://ads.roku.com/'>Ad</a>"
end function

function readHtml(html as string,url as string,enableScripts=true as boolean) as object
    pg=newPage(webHost(url),url)
    html=left(html,1100000)
    html=rx("<!--[\s\S]*?-->").replaceAll(html," ")
    heading=rx("<title[^>]*>([^<]{1,240})</title>").match(html)
    if heading.count()>1 then pg.title=cleanText(heading[1])
    effects={applied:0,skipped:0,writes:[],title:pg.title}
    if enableScripts then effects=jsPage(html,pg.title)
    pg.changes=effects.writes
    pg.ran=effects.applied
    pg.skipped=effects.skipped
    pg.title=effects.title
    for each el in ["script","style","svg","template","iframe","form","noscript"]
        html=rx("<"+el+"\b[^>]*>[\s\S]*?</"+el+"\s*>").replaceAll(html," ")
    end for
    html=rx("<head\b[^>]*>[\s\S]*?</head>").replaceAll(html," ")
    html=left(html,90000)
    tokenRx=rx("<[^>]{1,2048}>|[^<]+")
    aRx=rx("\shref\s*=\s*(""[^""]*""|'[^']*'|[^\s>]+)")
    blockRx=rx("^</?(p|div|li|ul|h[1-6]|br|main|section|article|nav|tr|hr|header|footer|blockquote)\b")
    startA=rx("^<a(\s|>)")
    endA=rx("^</a\s*>")
    hRx=rx("^<h[1-6]\b")
    txt=""
    kind="text"
    link=""
    idRx=rx("\sid\s*=\s*(""[^""]+""|'[^']+'|[a-z0-9_-]+)")
    editable=rx("^<(p|span|h[1-6]|div|li|strong|em|b|small)\b")
    tokens=tokenRx.matchAll(html)
    tokIndex=-1
    skipTo=-1
    for each token in tokens
        tokIndex=tokIndex+1
        if pg.rows.count()>=160 then exit for
        t=token[0]
        if tokIndex<=skipTo
            ' Original text node was replaced.
        else if left(t,1)<>"<"
            if kind<>"skip" then txt=txt+" "+t
        else if startA.isMatch(t)
            addLine(pg,txt,link,kind)
            txt=""
            kind="text"
            link=""
            hit=aRx.match(t)
            if hit.count()>1
                href=hit[1]
                if left(href,1)=chr(34) or left(href,1)="'" then href=mid(href,2,len(href)-2)
                link=address(href,url)
                if link<>""
                    kind="link"
                else
                    kind="skip"
                    pg.removed=pg.removed+1
                end if
            end if
        else if endA.isMatch(t) or (blockRx.isMatch(t) and kind<>"link" and kind<>"skip")
            addLine(pg,txt,link,kind)
            txt=""
            link=""
            kind="text"
            if hRx.isMatch(t) then kind="heading"
        end if
        if effects.writes.count()>0 and kind<>"skip" and editable.isMatch(t) and tokIndex+1<tokens.count()
            found=idRx.match(t)
            if found.count()>1
                ident=found[1]
                if left(ident,1)=chr(34) or left(ident,1)="'" then ident=mid(ident,2,len(ident)-2)
                j=tokIndex+1
                if left(tokens[j][0],1)<>"<" then j=j+1
                if j<tokens.count() and left(tokens[j][0],2)="</"
                    for z=effects.writes.count()-1 to 0 step -1
                        if effects.writes[z].id=ident
                            txt=txt+" "+effects.writes[z].txt
                            skipTo=j-1
                            exit for
                        end if
                    end for
                end if
            end if
        end if
    end for
    addLine(pg,txt,link,kind)
    if pg.rows.count()=0 then addLine(pg,"No static text. This site may require a modern browser.","","text")
    return pg
end function
