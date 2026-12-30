sub init()
    m.top.functionName="fetch"
end sub

' One worker owns the HTTP agent. Cookie data never enters SceneGraph fields.
sub fetch()
    inbox=CreateObject("roMessagePort")
    m.top.observeField("request",inbox)
    job=m.top.request
    lastId=-1
    host=""
    req=invalid
    m.reset=false
    while true
        if job<>invalid
            if job.serial>lastId
                lastId=job.serial
                url=address(job.url,"")
                if url=""
                    m.top.pageOut={err:"Blocked or unsupported address."}
                else
                    if host<>webHost(url) or m.reset or not m.top.cookies
                        if req<>invalid then req.clearCookies()
                        host=webHost(url)
                        req=CreateObject("roUrlTransfer")
                        req.setCertificatesFile("common:/certs/ca-bundle.crt")
                        req.enablePeerVerification(true)
                        req.enableHostVerification(true)
                        req.addHeader("Accept","text/html, text/plain")
                        req.addHeader("Range","bytes=0-1099999")
                        if m.top.cookies then req.enableCookies()
                        m.reset=false
                    end if
                    downloadPage(req,url,job)
                end if
            end if
        end if
        ev=wait(0,inbox)
        job=ev.getData()
    end while
end sub

sub downloadPage(req as object,url as string,job as object)
    port=CreateObject("roMessagePort")
    req.setMessagePort(port)
    if job.queryField<>""
        url=searchURL(url,job.queryField,req.escape(job.queryText))
        if url=""
            m.top.pageOut={err:"Invalid or too long search. Try fewer characters."}
            return
        end if
    end if
    req.setUrl(url)
    file="tmp:/reader-page-"+job.serial.toStr()+".html"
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
            m.reset=true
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
                pg=readHtml(body,url,job.allowJs)
                if len(body)<=240000 then pg.sourceText=body
            end if
            m.top.pageOut=pg
            return
        end if
    end while
end sub
