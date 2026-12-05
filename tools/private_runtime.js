// Private client: persistent engine speed; network/event wall clocks stay unchanged.
(function () {
    var key = 'db2.private.gameSpeed';
    function valid(value) {
        value = Number(value);
        return isFinite(value) && Math.floor(value) === value && value >= 1 && value <= 20;
    }
    var saved = Number(cc.sys.localStorage.getItem(key));
    var rate = valid(saved) ? saved : 1;
    // Native bundle scripts load before Director.init creates its scheduler.
    // Bind lazily, then retry on scene launch; never abort bundle evaluation.
    var scheduler = null, setEngineScale = null, wrappedScale = null;
    var base = 1;
    var label = null, speedNode = null;
    var positionKey = 'db2.private.speedPosition.v1', savedPosition = null;
    try { var position = JSON.parse(cc.sys.localStorage.getItem(positionKey) || 'null');
        if (position && typeof position.x === 'number' && typeof position.y === 'number' && isFinite(position.x) && isFinite(position.y)) savedPosition = position;
    } catch (ignored) {}
    function clampPosition(node, canvas, x, y) {
        var maxX = Math.max(0, canvas.width / 2 - node.width / 2 - 8);
        var maxY = Math.max(0, canvas.height / 2 - node.height / 2 - 8);
        node.setPosition(Math.max(-maxX, Math.min(maxX, x)), Math.max(-maxY, Math.min(maxY, y)));
    }
    function remember(node, canvas) {
        savedPosition = { x: canvas.width ? node.x / canvas.width : 0, y: canvas.height ? node.y / canvas.height : 0 };
        cc.sys.localStorage.setItem(positionKey, JSON.stringify(savedPosition));
    }
    function stop(event) { if(event && event.stopPropagation)event.stopPropagation(); }
    function localPoint(canvas, event) {
        if (!event || !event.getLocation) return null;
        var p = event.getLocation();return canvas.convertToNodeSpaceAR ? canvas.convertToNodeSpaceAR(p) : p;
    }
    function bindScheduler() {
        var current = cc.director.getScheduler();
        if (!current || typeof current.setTimeScale !== 'function') return false;
        if (current === scheduler) return true;
        if (scheduler && scheduler.setTimeScale === wrappedScale) scheduler.setTimeScale = setEngineScale;
        scheduler = current;
        setEngineScale = current.setTimeScale;
        base = current.getTimeScale ? Number(current.getTimeScale()) : 1;
        if (!isFinite(base) || base < 0) base = 1;
        wrappedScale = function (value) {
            base = Number(value);
            if (!isFinite(base) || base < 0) base = 1;
            apply();
        };
        current.setTimeScale = wrappedScale;
        return true;
    }
    function apply() {
        if (bindScheduler()) setEngineScale.call(scheduler, Math.min(base * rate, 20));
    }
    var api = window.DB2PrivateRuntime = {
        getSpeed: function () { return rate; },
        setSpeed: function (value) {
            if (!valid(value)) throw new Error('Speed must be an integer from 1 to 20');
            rate = Number(value);cc.sys.localStorage.setItem(key, String(rate));
            apply();
            try {
                var battle = window.__require('battleScene').instance;
                if (battle && battle.areaNode) battle.areaNode.updateSpinesSpeed_();
            } catch (ignored) {}
            if (label) label.string = rate + '×';if(window.DB2PrivateFonts)window.DB2PrivateFonts.custom(label);
        },
        mount: function () {
            var canvas = cc.Canvas.instance && cc.Canvas.instance.node;
            if (!canvas) return;
            var existing = canvas.getChildByName('DB2PrivateSpeed');
            if (existing) { speedNode = existing;clampPosition(existing,canvas,savedPosition?savedPosition.x*canvas.width:existing.x,savedPosition?savedPosition.y*canvas.height:existing.y);return; }
            var node = new cc.Node('DB2PrivateSpeed');node.parent = canvas;speedNode = node;
            node.zIndex = 31000;node.setContentSize(46, 46);
            clampPosition(node, canvas, savedPosition ? savedPosition.x * canvas.width : canvas.width / 2 - 60,
                savedPosition ? savedPosition.y * canvas.height : canvas.height / 2 - 100);
            var graphics = node.addComponent(cc.Graphics);
            graphics.fillColor = cc.color(20, 30, 48, 235);
            graphics.circle(0, 0, 23);graphics.fill();
            var text = new cc.Node();text.parent = node;
            label = text.addComponent(cc.Label);label.fontSize = 16;label.lineHeight = 20;label.string = rate + '×';if(window.DB2PrivateFonts)window.DB2PrivateFonts.custom(label);
            var touch = null, holdTimer = null, held = false;
            function holdCheck(){if(!touch||touch.moved)return;var left=2000-(Date.now()-touch.began);if(left>5){holdTimer=setTimeout(holdCheck,left);return;}held=true;api.openSpeed();}
            function clearHold(){clearTimeout(holdTimer);holdTimer=null;}
            node.on(cc.Node.EventType.TOUCH_START, function (event) {
                stop(event);var p = localPoint(canvas, event);touch = p ? { x:p.x, y:p.y, nodeX:node.x, nodeY:node.y, moved:false, began:Date.now() } : null;held=false;clearHold();if(touch)holdTimer=setTimeout(holdCheck,2000);
            });
            node.on(cc.Node.EventType.TOUCH_MOVE, function (event) {
                stop(event);var p = localPoint(canvas, event);if (!touch || !p) return;
                var dx=p.x-touch.x, dy=p.y-touch.y;
                if (dx*dx+dy*dy > 36) { touch.moved=true;clearHold(); }
                if (touch.moved) clampPosition(node, canvas, touch.nodeX+dx, touch.nodeY+dy);
            });
            node.on(cc.Node.EventType.TOUCH_END, function (event) {
                stop(event);
                clearHold();if (touch && touch.moved) remember(node,canvas);else if(!held){if(touch&&Date.now()-touch.began>=2000)api.openSpeed();else api.openToolbox();}
                touch=null;
            });
            node.on(cc.Node.EventType.TOUCH_CANCEL, function (event) { stop(event);clearHold();if(touch && touch.moved)remember(node,canvas);touch=null; });
        },
        openToolbox: function () {
            var U=window.DB2PrivateUI,c=U&&U.canvas();if(!c)return;
            U.destroy(c.getChildByName('DB2PrivateAutoQuick'));U.destroy(c.getChildByName('DB2PrivateToolbox'));
            var box=new cc.Node('DB2PrivateToolbox');box.parent=c;box.zIndex=32400;box.setContentSize(248,244);
            var x=speedNode?speedNode.x:0,y=speedNode?speedNode.y-154:0;
            box.setPosition(Math.max(-c.width/2+140,Math.min(c.width/2-140,x)),Math.max(-c.height/2+110,Math.min(c.height/2-110,y)));
            box.addComponent(cc.BlockInputEvents);var g=box.addComponent(cc.Graphics);g.fillColor=cc.color(16,25,40,250);g.roundRect(-124,-122,248,244,12);g.fill();
            U.text(box,window.DB2PrivateI18n.t('tools.title'),20,-16,92,172,34);
            U.button(box,'×',44,96,92,function(){U.destroy(box);},true);
            U.button(box,window.DB2PrivateI18n.t('tools.speed'),208,0,37,function(){U.destroy(box);api.openSpeed();});
            U.button(box,'Nâng tất cả lên 5★',208,0,-20,function(){U.destroy(box);api.upgradeAllToFive();});
            U.button(box,window.DB2PrivateNext&&window.DB2PrivateNext.isRunning()?'Dừng tự bấm ải':'Tự bấm ải tiếp',208,0,-77,function(){U.destroy(box);if(window.DB2PrivateNext)window.DB2PrivateNext.toggle();},true);
        },
        upgradeAllToFive: function () {
            var R=window.__require,view=R('baseView'),socket=R('socket');
            if(!R('serverMain').player||!socket.isConnected){view.addHintPanel('Hãy vào nhân vật trước khi nâng sao.');return;}
            var route='logic.teamHandler.privateUpgradeAllToFive';
            view.addLoading();socket.request(route,{preview:true},function(result){
                view.removeLoading();var data=result&&result._temp;
                if(!data||!data.roleCount){view.addHintPanel('Không có tướng đủ mảnh và vàng để nâng thêm sao.');return;}
                var message='Dự kiến nâng '+data.roleCount+' tướng, tăng '+data.starsGained+' sao.\nDùng '+data.soulSpent+' mảnh tướng và '+data.coinSpent+' vàng'+(data.gemSpent?' và '+data.gemSpent+' kim cương':'')+'.\nTướng thiếu nguyên liệu sẽ dừng ở mức hiện có. Tiếp tục?';
                view.addMessageBox(message,function(){
                    view.addLoading();socket.request(route,{preview:false},function(done){
                        view.removeLoading();var applied=done&&done._temp||{};
                        view.addHintPanel(applied.roleCount?'Đã nâng '+applied.roleCount+' tướng, tăng '+applied.starsGained+' sao.':'Không còn tướng đủ nguyên liệu để nâng.');
                    });
                });
            });
        },
        openSpeed: function () {
            var U=window.DB2PrivateUI;if(!U)return;
            var m=U.floating('DB2PrivateControls',window.DB2PrivateI18n.t("runtime.002"),300,200,speedNode?speedNode.x:0,speedNode?speedNode.y-130:0);if(!m)return;
            var b=m.box,width=b.width-64,read=U.text(b,rate+'×',26,0,24,100,36);
            var track=new cc.Node();track.parent=b;track.setPosition(0,-15);track.setContentSize(width,46);
            var g=track.addComponent(cc.Graphics);g.fillColor=cc.color(70,87,110);g.roundRect(-width/2,-4,width,8,4);g.fill();
            var handle=new cc.Node();handle.parent=track;var hg=handle.addComponent(cc.Graphics);hg.fillColor=cc.color(245,174,68);hg.circle(0,0,12);hg.fill();
            function refresh(){read.string=rate+'×';handle.setPosition(-width/2+(rate-1)/19*width,0);}
            function slide(e){stop(e);var p=track.convertToNodeSpaceAR(e.getLocation());api.setSpeed(Math.max(1,Math.min(20,1+Math.round((p.x+width/2)/width*19))));refresh();}
            track.on(cc.Node.EventType.TOUCH_START,slide);track.on(cc.Node.EventType.TOUCH_MOVE,slide);track.on(cc.Node.EventType.TOUCH_END,stop);

            U.button(b,'−',44,-108,-69,function(){api.setSpeed(Math.max(1,rate-1));refresh();},true);
            U.button(b,'+',44,108,-69,function(){api.setSpeed(Math.min(20,rate+1));refresh();},true);refresh();
        },
        getPosition: function () { return savedPosition ? {x:savedPosition.x,y:savedPosition.y} : null; },
        reportResponseError: function (route, error) {
            var message = 'Client response error [' + route + ']: ' + ((error && (error.stack || error.message)) || String(error));
            console.error(message);
            try {
                var view = window.__require('baseView');view.removeLoading();
                var detail=String((error&&(error.message||error.stack))||error||'').split('\n')[0].slice(0,110);
                view.addHintPanel(window.DB2PrivateI18n.t('runtime.clientError',[route,detail]));
            } catch (ignored) {}
            try { window.__require('helper').sendError(message); } catch (ignored) {}
        }
    };
    apply();
    cc.director.on(cc.Director.EVENT_AFTER_SCENE_LAUNCH, function () { api.mount();apply(); });
}());
