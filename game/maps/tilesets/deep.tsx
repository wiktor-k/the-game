<?xml version="1.0" encoding="UTF-8"?>
<tileset version="1.10" tiledversion="1.11.2" name="deep" tilewidth="16" tileheight="16" tilecount="20" columns="4">
 <image source="../../assets/starcube/Backgrounds/Tilesets/TilesetDeep.png" width="64" height="80"/>
 <tile id="16">
  <animation>
   <frame tileid="16" duration="250"/>
   <frame tileid="17" duration="250"/>
   <frame tileid="18" duration="250"/>
   <frame tileid="19" duration="250"/>
  </animation>
 </tile>
 <wangsets>
  <wangset name="Deep water" type="corner" tile="15">
   <wangcolor name="Deep" color="#ff0000" tile="15" probability="1"/>
   <wangcolor name="Shallow" color="#00ff00" tile="0" probability="1"/>
   <wangtile tileid="0" wangid="0,2,0,2,0,2,0,2"/>
   <wangtile tileid="1" wangid="0,2,0,2,0,2,0,1"/>
   <wangtile tileid="2" wangid="0,1,0,2,0,2,0,2"/>
   <wangtile tileid="3" wangid="0,1,0,2,0,2,0,1"/>
   <wangtile tileid="4" wangid="0,2,0,2,0,1,0,2"/>
   <wangtile tileid="5" wangid="0,2,0,2,0,1,0,1"/>
   <wangtile tileid="6" wangid="0,1,0,2,0,1,0,2"/>
   <wangtile tileid="7" wangid="0,1,0,2,0,1,0,1"/>
   <wangtile tileid="8" wangid="0,2,0,1,0,2,0,2"/>
   <wangtile tileid="9" wangid="0,2,0,1,0,2,0,1"/>
   <wangtile tileid="10" wangid="0,1,0,1,0,2,0,2"/>
   <wangtile tileid="11" wangid="0,1,0,1,0,2,0,1"/>
   <wangtile tileid="12" wangid="0,2,0,1,0,1,0,2"/>
   <wangtile tileid="13" wangid="0,2,0,1,0,1,0,1"/>
   <wangtile tileid="14" wangid="0,1,0,1,0,1,0,2"/>
   <wangtile tileid="15" wangid="0,1,0,1,0,1,0,1"/>
  </wangset>
 </wangsets>
</tileset>
