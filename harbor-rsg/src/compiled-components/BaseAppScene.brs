sub init()
    m.engine=m.top.findNode("harborRsg")
    m.engine.observeField("result","renderResult")
    m.limit=m.top.findNode("limit")
    m.limit.observeField("fire","timedOut")
    m.serial=0
    m.top.backgroundURI=""
    m.top.backgroundColor="0x0c1823ff"
    m.top.setFocus(true)
    m.nav=["Start page","Open address","Bookmarks","Save page","Script lab","Inline JS: on","Cookies: off","Help"]
    m.cookies=false
    m.jobId=0
    m.inline=true
    m.player=m.top.findNode("player")
    m.startup=m.top.findNode("startup")
    m.startup.observeField("fire","startupExpired")
    m.player.observeField("state","playbackChanged")
    m.side=makeRows("sidebar",8,53,262)
    m.lines=makeRows("items",5,64,836)
    m.history=[]
    m.menuFocus=false
    m.navIndex=0
    m.busy=false
    m.registry=CreateObject("roRegistrySection","HarborReader")
    m.saved=[]
    if m.registry.exists("bookmarks")
        data=parseJson(m.registry.read("bookmarks"))
        if type(data)="roArray" then m.saved=data
    end if
    m.sample="const shows = ['Orbit','North']; shows.map(s => s.toUpperCase()).join(' + ')"
    m.page=startPage()
    m.notice="OK runs an offline page. Press Left for tools."
    draw()
end sub

function makeRows(parentId as string, count as integer, spacing as integer, w as integer) as object
    rows=[]
    parent=m.top.findNode(parentId)
    for i=0 to count-1
        tile=parent.createChild("Rectangle")
        tile.translation=[0,i*spacing]
        tile.width=w
        tile.height=spacing-6
        label=tile.createChild("Label")
        label.translation=[14,0]
        label.width=w-28
        label.height=spacing-6
        label.vertAlign="center"
        label.font="font:SmallSystemFont"
        rows.push({tile:tile,caption:label})
    end for
    return rows
end function

function startPage() as object
    pg=newPage("Explore","Public pages and direct video links. No account sign-in.")
    addLine(pg,"RSG demo   /   Read a page with ads","reader:rsg","link")
    addLine(pg,"JavaScript demo   /   Tonight on Harbor","reader:demo","link")
    for each pair in [["Example page","example.com"],["Hulu","www.hulu.com"],["Netflix","www.netflix.com"],["Disney+","www.disneyplus.com"],["Prime Video","www.primevideo.com"],["HBO Max","www.hbomax.com"],["YouTube","www.youtube.com"],["Apple TV","tv.apple.com"],["Paramount+","www.paramountplus.com"],["Peacock","www.peacocktv.com"],["ESPN","www.espn.com"],["Crunchyroll","www.crunchyroll.com"],["Tubi","tubitv.com"],["Pluto TV","pluto.tv"],["Plex","www.plex.tv"],["Wikipedia","en.wikipedia.org"],["Hacker News","news.ycombinator.com"]]
        addLine(pg,pair[0],"https://"+pair[1]+"/","link")
    end for
    return pg
end function

sub paintRow(r as object,s as string,chosen as boolean,accent as boolean)
    r.tile.visible=true
    r.caption.text=s
    r.tile.color="0x182a39ff"
    r.caption.color="0xd9e5eeff"
    if accent then r.caption.color="0x70e5caff"
    if chosen
        r.tile.color="0x70e5caff"
        r.caption.color="0x0c1823ff"
    end if
end sub

function isSaved(url as string) as integer
    for i=0 to m.saved.count()-1
        if m.saved[i]=url then return i
    end for
    return -1
end function

sub draw()
    pg=m.page
    if isSaved(pg.url)>=0
        m.nav[3]="Remove saved"
    else
        m.nav[3]="Save page"
    end if
    for i=0 to 7
        paintRow(m.side[i],m.nav[i],m.menuFocus and m.navIndex=i,false)
    end for
    m.top.findNode("title").text=pg.title
    addr=pg.url
    if addr="" then addr="Local page"
    m.top.findNode("address").text=addr
    startAt=int(pg.cursor/5)*5
    for i=0 to 4
        ix=startAt+i
        if ix<pg.rows.count()
            row=pg.rows[ix]
            prefix=""
            if row.kind="link" then prefix=">  "
            paintRow(m.lines[i],prefix+row.label,not m.menuFocus and pg.cursor=ix,row.kind<>"text")
        else
            m.lines[i].tile.visible=false
        end if
    end for
    badge="Reader  0.6"
    if pg.ran<>invalid then badge="JS   "+pg.ran.toStr()+" run    "+pg.skipped.toStr()+" skipped"
    m.top.findNode("mode").text=badge+"     /     "+(pg.cursor+1).toStr()+" of "+pg.rows.count().toStr()
    hint="Left opens the menu. Right skips to the next group."
    if not m.menuFocus and pg.rows[pg.cursor].url<>"" then hint=pg.rows[pg.cursor].url
    if pg.rows[pg.cursor].url="reader:demo" then hint="OK   Run a local script that changes page text"
    if m.notice<>"" then hint=m.notice
    m.top.findNode("status").text=hint
end sub

sub navigate(pg as object)
    if m.history.count()>=8 then m.history.shift()
    m.history.push(m.page)
    m.page=pg
    m.menuFocus=false
    m.notice=""
    if pg.removed>0 then m.notice=pg.removed.toStr()+" links omitted, including unsupported addresses."
    draw()
end sub

sub visit(s as string,refresh as boolean,queryField="" as string,queryText="" as string)
    if s="reader:rsg"
        m.reload=false
        pg=newPage("Harbor News","Offline RSG 2.0 demo")
        pg.sourceText="<h1>Weekend guide</h1><aside class='ad-slot'>Banner ad</aside><p id='schedule'><b>Original schedule</b></p><div data-ad-slot='2'>Sponsored listing</div><a href='https://example.com/'><img alt='Visit Example'></a><form><input type='password'></form>"
        pg.changes=[{id:"schedule",txt:"Tonight: Orbit & North"}]
        startReader(pg)
        return
    end if
    if s="reader:demo"
        navigate(readHtml(demoSource(),"",m.inline))
        m.notice="Offline demo   /   Toggle Inline JS in the menu and reopen to compare."
        draw()
        return
    end if
    url=address(s,"")
    if url=""
        m.notice="Unsupported address or blocked domain. Enter an HTTPS web address."
        draw()
        return
    end if
    formatName=mediaKind(url)
    if formatName<>""
        content=CreateObject("roSGNode","ContentNode")
        content.url=url
        content.title=webHost(url)
        content.streamFormat=formatName
        m.player.content=content
        m.player.visible=true
        m.player.setFocus(true)
        m.started=false
        m.startup.control="start"
        m.player.control="play"
        return
    end if
    m.reload=refresh
    m.busy=true
    m.notice="Loading "+webHost(url)+" ...   Back cancels"
    draw()
    m.jobId=m.jobId+1
    fresh=(m.fetcher=invalid)
    if fresh
        m.fetcher=CreateObject("roSGNode","FetchPage")
        m.fetcher.cookies=m.cookies
    end if
    m.fetcher.observeField("pageOut","receive")
    m.fetcher.request={url:url,serial:m.jobId,allowJs:m.inline,queryField:queryField,queryText:queryText}
    if fresh then m.fetcher.control="run"
end sub

sub resetWorker()
    if m.fetcher=invalid then return
    m.fetcher.unobserveField("pageOut")
    m.fetcher.control="stop"
    m.fetcher=invalid
end sub

sub startupExpired()
    if not m.player.visible or m.started then return
    stopPlayback()
    m.notice="No playback after 25 seconds. Check the connection or try another source."
    draw()
end sub

sub stopPlayback()
    m.startup.control="stop"
    m.player.visible=false
    m.player.control="stop"
    m.top.setFocus(true)
end sub

sub playbackChanged()
    if not m.player.visible then return
    if m.player.state="playing" or m.player.state="paused"
        m.started=true
        m.startup.control="stop"
    else if m.player.state="finished" or m.player.state="error" or m.player.state="stopped"
        m.notice="Playback finished."
        if not m.started then m.notice="Playback ended before it started. Try a different source."
        if m.player.state="error" then m.notice="Roku playback error "+m.player.errorCode.toStr()+". Try another source."
        stopPlayback()
        draw()
    end if
end sub

sub receive()
    if not m.busy then return
    pg=m.fetcher.pageOut
    m.fetcher.unobserveField("pageOut")
    if pg.sourceText<>invalid
        startReader(pg)
        return
    end if
    finishPage(pg)
end sub

sub startReader(pg as object)
    m.busy=true
    m.serial=m.serial+1
    sourceText=pg.sourceText
    pg.delete("sourceText")
    m.pending=pg
    m.notice="Reading page with RSG 2.0 ...   Back cancels"
    draw()
    m.limit.control="start"
    changes=[]
    if pg.changes<>invalid then changes=pg.changes
    pg.delete("changes")
    m.engine.request=m.serial.toStr()+":"+formatJson({html:sourceText,changes:changes})
end sub

sub timedOut()
    if m.pending<>invalid then readerFallback()
end sub

sub readerFallback()
    pg=m.pending
    m.pending=invalid
    m.limit.control="stop"
    if pg.rows.count()=0 then pg.err="RSG reader unavailable. Check Roku OS version."
    finishPage(pg)
end sub

sub renderResult()
    if m.pending=invalid then return
    result=parseJson(m.engine.result)
    if result=invalid then return
    if result.id<>m.serial.toStr() then return
    if result.error<>invalid
        readerFallback()
        return
    end if
    pg=m.pending
    m.pending=invalid
    m.limit.control="stop"
    pg.rows=[]
    pg.removed=0
    for each row in result.rows
        url=""
        if row.href<>""
            url=address(row.href,pg.url)
            if url="" then pg.removed=pg.removed+1
        end if
        if row.form<>invalid
            if row.form.type="search"
                target=searchAction(row.form.action,pg.url)
                if target<>""
                    if pg.rows.count()<160 then pg.rows.push({label:"Search this site",kind:"link",url:target,queryField:row.form.field})
                end if
                row.text=""
            end if
        end if
        beforeCount=pg.rows.count()
        if row.href="" or url<>"" then addLine(pg,row.text,url,row.kind)
        if row.codec<>invalid
            for k=beforeCount to pg.rows.count()-1
                pg.rows[k].codec=row.codec
            end for
        end if
    end for
    if pg.rows.count()=0 then addLine(pg,"No readable static content.","","text")
    finishPage(pg)
    m.notice="RSG   /   "+result.removed.toStr()+" ad sections hidden   /   "+pg.removed.toStr()+" links omitted"
    draw()
end sub

sub finishPage(pg as object)
    m.busy=false
    if pg.err<>invalid
        m.notice=pg.err
        draw()
    else if m.reload
        m.page=pg
        m.notice="Reloaded"
        draw()
    else
        navigate(pg)
    end if
end sub

sub keyboard(which as string)
    m.editKind=which
    dlg=CreateObject("roSGNode","StandardKeyboardDialog")
    if which="search"
        dlg.title="Public search on "+webHost(m.searchTarget)+". No passwords."
        dlg.text=""
        dlg.buttons=["Search","Cancel"]
    else if which="script"
        dlg.title="JavaScript subset   /   No network access"
        dlg.text=m.sample
        dlg.buttons=["Run","Cancel"]
    else
        dlg.title="HTTPS page or video URL. No passwords."
        dlg.text=""
        dlg.buttons=["Go","Cancel"]
    end if
    m.dialogBox=dlg
    dlg.observeField("buttonSelected","entered")
    m.top.dialog=dlg
end sub

sub entered()
    dlg=m.dialogBox
    value=dlg.text
    selection=dlg.buttonSelected
    dlg.unobserveField("buttonSelected")
    dlg.close=true
    m.top.setFocus(true)
    if selection<>0 then return
    if m.editKind="search"
        value=value.trim()
        if value="" or len(value)>120
            m.notice="Enter 1 to 120 characters."
            draw()
            return
        end if
        visit(m.searchTarget,false,m.searchField,value)
    else if m.editKind="script"
        m.sample=value
        r=jsRun(value)
        pg=newPage("Script lab","")
        if r.err=""
            addLine(pg,"Result   "+r.output,"","heading")
        else
            addLine(pg,r.err,"","heading")
        end if
        if r.err=""
            for each entry in r.logs
                addLine(pg,"Console: "+entry,"","text")
            end for
        end if
        addLine(pg,left(value,512),"","text")
        addLine(pg,"No host APIs. Select Script lab to edit again.","","text")
        navigate(pg)
    else
        visit(value,false)
    end if
end sub

sub menuPick()
    if m.navIndex=0
        navigate(startPage())
    else if m.navIndex=1
        keyboard("url")
    else if m.navIndex=2
        pg=newPage("Bookmarks","")
        for each entry in m.saved
            addLine(pg,left(entry,52),entry,"link")
        end for
        if pg.rows.count()=0 then addLine(pg,"Choose Save page on a website to bookmark it.","","text")
        navigate(pg)
    else if m.navIndex=3
        u=m.page.url
        if webHost(u)="" or instr(1,u,"?")>0
            m.notice="Only public pages without query strings can be saved."
        else
            ix=isSaved(u)
            if ix>=0
                m.saved.delete(ix)
                m.notice="Bookmark removed."
            else if m.saved.count()>=12 or len(u)>256
                m.notice="Limit of 12 bookmarks, each up to 256 characters."
            else
                m.saved.push(u)
                m.notice="Saved on this Roku."
            end if
            if not m.registry.write("bookmarks",formatJson(m.saved)) then m.notice="Could not save bookmarks."
            if not m.registry.flush() then m.notice="Could not save bookmarks."
        end if
        draw()
    else if m.navIndex=4
        keyboard("script")
    else if m.navIndex=5
        m.inline=not m.inline
        m.nav[5]="Inline JS: off"
        if m.inline then m.nav[5]="Inline JS: on"
        m.notice="Reopen a page to apply this session setting."
        draw()
    else if m.navIndex=6
        resetWorker()
        m.cookies=not m.cookies
        m.nav[6]="Cookies: off"
        m.notice="Cookie session closed. Previously loaded pages may remain in Back history."
        if m.cookies
            m.nav[6]="Cookies: on"
            m.notice="Cookies enabled for one site at a time. Reload to apply."
        end if
        draw()
    else
        pg=newPage("How to use Harbor","")
        addLine(pg,"Cookies are optional. Switch off to end the session.","","text")
        addLine(pg,"Public searches send your terms in the URL.","","text")
        addLine(pg,"Open address accepts a website name or HTTPS URL.","","text")
        addLine(pg,"Select a link with OK. Back returns to the prior page.","","text")
        addLine(pg,"Domain rules remove some ad and tracking links.","","text")
        addLine(pg,"Small inline scripts can update titles and text.","","text")
        addLine(pg,"No sign-ins, protected video or native app control.","","text")
        addLine(pg,"Open an authorized direct .mp4 or .m3u8 video with Open address. Back stops playback.","","text")
        addLine(pg,"Only bookmarks persist. Never enter account details.","","text")
        navigate(pg)
    end if
end sub

function onKeyEvent(key as string,press as boolean) as boolean
    if not press then return false
    if m.player.visible
        if key<>"back" then return false
        stopPlayback()
        return true
    end if
    if m.busy
        if key="back"
            if m.pending<>invalid
                m.pending=invalid
                m.limit.control="stop"
            else
                resetWorker()
            end if
            m.busy=false
            m.notice="Request cancelled."
            draw()
        end if
        return true
    end if
    m.notice=""
    if key="back"
        if m.menuFocus
            m.menuFocus=false
        else if m.history.count()>0
            m.page=m.history.pop()
        else
            return false
        end if
    else if key="options"
        keyboard("url")
        return true
    else if key="replay" and webHost(m.page.url)<>""
        visit(m.page.url,true)
        return true
    else if key="left"
        m.menuFocus=true
    else if key="right"
        if m.menuFocus
            m.menuFocus=false
        else
            m.page.cursor=m.page.cursor+5
            if m.page.cursor>=m.page.rows.count() then m.page.cursor=m.page.rows.count()-1
        end if
    else if key="up" or key="down"
        delta=1
        if key="up" then delta=-1
        if m.menuFocus
            m.navIndex=(m.navIndex+delta+8) mod 8
        else
            count=m.page.rows.count()
            m.page.cursor=(m.page.cursor+delta+count) mod count
        end if
    else if key="OK"
        if m.menuFocus
            menuPick()
            return true
        else if m.page.rows[m.page.cursor].url<>""
            selected=m.page.rows[m.page.cursor]
            if selected.queryField<>invalid
                m.searchTarget=selected.url
                m.searchField=selected.queryField
                keyboard("search")
                return true
            end if
            if selected.codec<>invalid and mediaKind(selected.url)="mp4"
                info=CreateObject("roDeviceInfo")
                capability=info.canDecodeVideo({codec:selected.codec})
                if capability<>invalid
                    if capability.result=false
                        m.notice="Unsupported video codec ("+selected.codec+"). Choose another source."
                        draw()
                        return true
                    end if
                end if
            end if
            visit(selected.url,false)
            return true
        end if
    else
        return false
    end if
    draw()
    return true
end function
