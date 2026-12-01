// Apply declarative server settings only. Downloaded JavaScript stays disabled.
(function () {
    var latest=null,hooked=false;
    function apply(){
        var R=window.__require;if(!R)return;
        var C=R('serverConfig'),E=R('buildExt'),D=R('dataApi'),v=latest;
        if(v){
            if(v.maxAwake===20)C.ROLE.CONSTS.MAX_AWAKE_LEVEL=20;
            if(v.equipmentSlots===5){
                C.EQUIPMENTS.CONSTS.ARTIFACT_ITEM_TYPES=[1,2,3,4,5].map(function(i){return 'artifactItem_'+i;});
                C.EQUIPMENTS.CONSTS.CAPSULE_ITEM_TYPES=[1,2,3,4,5].map(function(i){return 'capsuleItem_'+i;});
            }
            E.isSimpleAwake=false;
            E.scorePointShowHundredBt=true;
            if(window.DB2PrivateExpeditionBonus)window.DB2PrivateExpeditionBonus.apply(v.expeditionBonuses);
            var boxes=v.chapterBoxes||{};
            Object.keys(boxes).forEach(function(id){
                if(!/^\d+$/.test(id)||!D.bmap||!D.bmap.data||!D.bmap.data[id])return;
                ['box2','box3'].forEach(function(k){var value=boxes[id][k];if(typeof value==='string'&&value.length<=4096)D.bmap.data[id][k]=value;});
            });
        }
        // Authored floors share one enemy layout; stats rise with peak floors.
        if(latest&&latest.endlessMaxFloor===5000&&latest.endlessRevision===2&&D.smap&&D.smap.data&&D.bmap&&D.bmap.data&&D.bmap.data[401]&&D.mob){
            var map=D.smap.data,parent=D.bmap.data[401],base=map[43700];
            if(!base)throw Error('Missing endless floor template');
            function ids(no,zone){return base['mobZone'+zone].map(function(_,i){return 90000000+no*100+zone*10+i+1;});}
            for(var no=3701;no<=5000;no++){
                var id=40000+no;
                if(!map[id]){var row={};Object.keys(base).forEach(function(k){row[k]=base[k];});row.kindId=id;row.no=no;row.coin=371900+100*(no-3700);row.mobZone1=ids(no,1);row.mobZone2=ids(no,2);row.showMobIds=row.mobZone2.slice();row.showBossId=row.mobZone2[row.mobZone2.length-1];row.bmap=parent;map[id]=row;if(parent.smaps)parent.smaps.push(row);}
            }
            if(!D.mob.__db2EndlessGrowth){
                var findMob=D.mob.findById;
                D.mob.findById=function(id){
                    id=Number(id);var raw=id-90000000,n=Math.floor(raw/100),slot=raw%100,z=Math.floor(slot/10),i=slot%10-1;
                    if(n>=3701&&n<=5000&&(z===1||z===2)&&i>=0&&i<base['mobZone'+z].length){
                        if(!this.data[id]){var src=findMob.call(this,base['mobZone'+z][i]);if(!src)return null;var copy={};Object.keys(src).forEach(function(k){copy[k]=src[k];});var factor=1000+2*(n-3700)+(n%10===0?500:0);copy.kindId=id;['hp','atk','def','mdef'].forEach(function(k){copy[k]=Math.floor(src[k]*factor/1000);});this.data[id]=copy;}return this.data[id];
                    }
                    return findMob.call(this,id);
                };D.mob.__db2EndlessGrowth=true;
            }
        }
        var socket=R('socket');
        if(!socket.__db2BoxContentGuard&&typeof socket.request==='function'){
            var request=socket.request;
            socket.request=function(route,args){
                if(route==='logic.endlessHandler.begin'&&args&&latest&&latest.endlessRevision===2)args.endlessDataRevision=2;
                if(/\.selectBoxReward2?$/.test(route)){
                    var main=R('serverMain'),item=main.player&&main.player.bag.getItemByIdx(args.bagIndex);
                    if(item&&item.kindId===724&&(!latest||latest.contentRevision!==16)){
                        var base=R('baseView');base.removeLoading();base.addHintPanel(window.DB2PrivateI18n.t("server_config.001"));return;
                    }
                    args.clientContentRevision=16;
                }
                return request.apply(this,arguments);
            };
            socket.__db2BoxContentGuard=true;
        }
        if(window.DB2PrivateEventIcons)window.DB2PrivateEventIcons.install();
        if(window.DB2PrivateShopControls)window.DB2PrivateShopControls.install();
        C.PLAYER.FUNS.isRobot=function(id){return Number(id)<=0;};
        if(window.DB2NativeCompat)window.DB2NativeCompat();
        if(!hooked){var old=E.hackDataApi;E.hackDataApi=function(){var out=old?old.apply(this,arguments):undefined;apply();return out;};hooked=true;}
        function hide(){var c=cc.Canvas.instance&&cc.Canvas.instance.node;['PrivateTimePeakButton','PrivateTimePeakPanel'].forEach(function(name){var n=c&&c.getChildByName(name);if(n)n.destroy();});}
        try{cc.sys.localStorage.removeItem('db2.private.timePeak.enabled');if(window.DB2PrivateTimePeak){window.DB2PrivateTimePeak.mount=hide;window.DB2PrivateTimePeak.show=hide;}hide();}catch(e){}
    }
    window.DB2PrivateServerConfig={apply:function(response){
        var v=response&&response.runtimeConfig;
        if(v&&v.version===15&&v.maxAwake===20&&v.equipmentSlots===5)latest=v;
        try{apply();}catch(error){console.error('DB2 configuration:',error);}
    }};
}());
