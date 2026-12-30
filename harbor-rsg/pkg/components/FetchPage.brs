sub init()
    m.top.functionName="fetch"
end sub

sub fetch()
    url=address(m.top.addressIn,"")
    if url=""
        m.top.pageOut={err:"Blocked or unsupported address."}
        return
    end if
    port=CreateObject("roMessagePort")
    req=CreateObject("roUrlTransfer")
    req.setMessagePort(port)
    req.setCertificatesFile("common:/certs/ca-bundle.crt")
    req.enablePeerVerification(true)
    req.enableHostVerification(true)
    req.setUrl(url)
    req.addHeader("Accept","text/html, text/plain")
    req.addHeader("Range","bytes=0-1099999")
    file="tmp:/reader-page.html"
    if not req.asyncGetToFile(file)
        m.top.pageOut={err:"Could not start the request."}
        return
    end if
    fs=CreateObject("roFileSystem")
    clock=CreateObject("roTimespan")
    clock.mark()
    while true
        ev=wait(200,port)
        stat=fs.stat(file)
        tooBig=false
        if stat<>invalid then tooBig=(stat.size>1200000)
        if tooBig or clock.totalMilliseconds()>18000
            req.asyncCancel()
            deleteFile(file)
            m.top.pageOut={err:"Page exceeded the 1.2 MB or 18 second limit."}
            return
        end if
        if type(ev)="roUrlEvent"
            status=ev.getResponseCode()
            if status<>200 and status<>206
                deleteFile(file)
                m.top.pageOut={err:"Server or network error "+status.toStr()+". Try another page."}
                return
            end if
            mime=""
            headers=ev.getResponseHeaders()
            if headers<>invalid
                for each h in headers
                    if lcase(h)="content-type" then mime=lcase(headers[h])
                end for
            end if
            if instr(1,mime,"text/html")<>1 and instr(1,mime,"text/plain")<>1
                deleteFile(file)
                m.top.pageOut={err:"Only HTML and plain-text pages are supported."}
                return
            end if
            body=ReadAsciiFile(file)
            deleteFile(file)
            if instr(1,mime,"text/plain")=1
                pg=newPage(webHost(url),url)
                addLine(pg,left(body,9000),"","text")
                if pg.rows.count()=0 then addLine(pg,"Empty document.","","text")
            else
                pg=readHtml(body,url,m.top.allowJs)
                if pg.ran=0 and len(body)<=240000 then pg.sourceText=body
            end if
            m.top.pageOut=pg
            return
        end if
    end while
end sub