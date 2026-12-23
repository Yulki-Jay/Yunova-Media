# Emby 逐项兼容矩阵

> 自动生成；执行 `python3 -I scripts/emby_contract.py rebuild` 重建，`python3 -I scripts/emby_contract.py check` 检查。不要手改生成文件。

静态种子不是目标全量清单；447 项中 24 项有本地候选实现记录，其余未实现。候选状态不表示目标版本通过。YM-003 仅负责清单工具，不充当路由实现编号。条件性接口均保留，不因授权或环境缺失删除。

| method/path | operationId | 条件 | 实现 YM/位置 | 正向/异常测试 | 环境/证据 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| GET /Albums/{Id}/InstantMix | getAlbumsByIdInstantmix | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Albums/{Id}/Similar | getAlbumsByIdSimilar | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Artists | getArtists | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Artists/AlbumArtists | getArtistsAlbumartists | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Artists/InstantMix | getArtistsInstantmix | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Artists/Prefixes | getArtistsPrefixes | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Artists/{Id}/Similar | getArtistsByIdSimilar | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Artists/{Name} | getArtistsByName | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Artists/{Name}/Images/{Type} | getArtistsByNameImagesByType | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| HEAD /Artists/{Name}/Images/{Type} | headArtistsByNameImagesByType | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Artists/{Name}/Images/{Type}/{Index} | getArtistsByNameImagesByTypeByIndex | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| HEAD /Artists/{Name}/Images/{Type}/{Index} | headArtistsByNameImagesByTypeByIndex | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Audio/{Id}/hls1/{PlaylistId}/{SegmentId}.{SegmentContainer} | getAudioByIdHls1ByPlaylistidBySegmentidBySegmentcontainer | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| HEAD /Audio/{Id}/hls1/{PlaylistId}/{SegmentId}.{SegmentContainer} | headAudioByIdHls1ByPlaylistidBySegmentidBySegmentcontainer | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Audio/{Id}/main.m3u8 | getAudioByIdMainM3u8 | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Audio/{Id}/master.m3u8 | getAudioByIdMasterM3u8 | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| HEAD /Audio/{Id}/master.m3u8 | headAudioByIdMasterM3u8 | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Audio/{Id}/stream | getAudioByIdStream | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| HEAD /Audio/{Id}/stream | headAudioByIdStream | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Audio/{Id}/stream.{Container} | getAudioByIdByContainer | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| HEAD /Audio/{Id}/stream.{Container} | headAudioByIdByContainer | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Audio/{Id}/universal | getAudioByIdUniversal | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| HEAD /Audio/{Id}/universal | headAudioByIdUniversal | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Audio/{Id}/universal.{Container} | getAudioByIdByContainer | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| HEAD /Audio/{Id}/universal.{Container} | headAudioByIdByContainer | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /AudioCodecs | getAudiocodecs | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Auth/Keys | getAuthKeys | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Auth/Keys | postAuthKeys | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| DELETE /Auth/Keys/{Key} | deleteAuthKeysByKey | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Auth/Providers | getAuthProviders | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Branding/Configuration | getBrandingConfiguration | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Branding/Css | getBrandingCss | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Branding/Css.css | getBrandingCssCss | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Channels | getChannels | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Channels/Items/Latest | getChannelsItemsLatest | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Channels/{Id}/Items | getChannelsByIdItems | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Collections | postCollections | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| DELETE /Collections/{Id}/Items | deleteCollectionsByIdItems | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Collections/{Id}/Items | postCollectionsByIdItems | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Connect/Exchange | getConnectExchange | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Connect/Pending | getConnectPending | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Containers | getContainers | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| DELETE /Devices | deleteDevices | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Devices | getDevices | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Devices/CameraUploads | getDevicesCamerauploads | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Devices/CameraUploads | postDevicesCamerauploads | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Devices/Info | getDevicesInfo | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Devices/Options | getDevicesOptions | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Devices/Options | postDevicesOptions | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /DisplayPreferences/{DisplayPreferencesId} | postDisplaypreferencesByDisplaypreferencesid | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /DisplayPreferences/{Id} | getDisplaypreferencesById | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Dlna/ProfileInfos | getDlnaProfileinfos | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Dlna/Profiles | postDlnaProfiles | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Dlna/Profiles/Default | getDlnaProfilesDefault | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| DELETE /Dlna/Profiles/{Id} | deleteDlnaProfilesById | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Dlna/Profiles/{Id} | getDlnaProfilesById | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Dlna/Profiles/{Id} | postDlnaProfilesById | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Dlna/icons/{Filename} | getDlnaIconsByFilename | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Dlna/{UuId}/connectionmanager/connectionmanager | getDlnaByUuidConnectionmanagerConnectionmanager | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Dlna/{UuId}/connectionmanager/connectionmanager.xml | getDlnaByUuidConnectionmanagerConnectionmanagerXml | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Dlna/{UuId}/connectionmanager/control | postDlnaByUuidConnectionmanagerControl | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Dlna/{UuId}/contentdirectory/contentdirectory | getDlnaByUuidContentdirectoryContentdirectory | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Dlna/{UuId}/contentdirectory/contentdirectory.xml | getDlnaByUuidContentdirectoryContentdirectoryXml | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Dlna/{UuId}/contentdirectory/control | postDlnaByUuidContentdirectoryControl | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Dlna/{UuId}/description | getDlnaByUuidDescription | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Dlna/{UuId}/description.xml | getDlnaByUuidDescriptionXml | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Dlna/{UuId}/icons/{Filename} | getDlnaByUuidIconsByFilename | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Encoding/CodecConfiguration/Defaults | getEncodingCodecconfigurationDefaults | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Encoding/CodecInformation/Video | getEncodingCodecinformationVideo | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Environment/DefaultDirectoryBrowser | getEnvironmentDefaultdirectorybrowser | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Environment/DirectoryContents | getEnvironmentDirectorycontents | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Environment/Drives | getEnvironmentDrives | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Environment/NetworkDevices | getEnvironmentNetworkdevices | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Environment/NetworkShares | getEnvironmentNetworkshares | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Environment/ParentPath | getEnvironmentParentpath | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Environment/ValidatePath | postEnvironmentValidatepath | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /GameGenres | getGamegenres | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /GameGenres/{Name} | getGamegenresByName | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /GameGenres/{Name}/Images/{Type} | getGamegenresByNameImagesByType | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| HEAD /GameGenres/{Name}/Images/{Type} | headGamegenresByNameImagesByType | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /GameGenres/{Name}/Images/{Type}/{Index} | getGamegenresByNameImagesByTypeByIndex | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| HEAD /GameGenres/{Name}/Images/{Type}/{Index} | headGamegenresByNameImagesByTypeByIndex | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Games/SystemSummaries | getGamesSystemsummaries | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Games/{Id}/Similar | getGamesByIdSimilar | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Genres | getGenres | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Genres/{Name} | getGenresByName | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Genres/{Name}/Images/{Type} | getGenresByNameImagesByType | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| HEAD /Genres/{Name}/Images/{Type} | headGenresByNameImagesByType | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Genres/{Name}/Images/{Type}/{Index} | getGenresByNameImagesByTypeByIndex | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| HEAD /Genres/{Name}/Images/{Type}/{Index} | headGenresByNameImagesByTypeByIndex | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Images/General | getImagesGeneral | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Images/General/{Name}/{Type} | getImagesGeneralByNameByType | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Images/MediaInfo | getImagesMediainfo | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Images/MediaInfo/{Theme}/{Name} | getImagesMediainfoByThemeByName | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Images/Ratings | getImagesRatings | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Images/Ratings/{Theme}/{Name} | getImagesRatingsByThemeByName | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Images/Remote | getImagesRemote | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| DELETE /Items | deleteItems | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Items | getItems | 待目标实例核对 | YM-020 / crates/yunova-server/src/media.rs::emby_list_items | 编译通过；StartIndex/Limit 分页与逐条 UserData 实际收藏/已看读取已接线；HTTP 集成待执行 / user scope、malformed search/UUID/type/year inputs are guarded; integration pending | cargo check only; no target Emby connection / Batch SQL returns per-item user data and exact count uses the same title/type/Ids/favorite/played/year filters. | 候选实现（目标版本待核验） |
| GET /Items/Counts | getItemsCounts | 待目标实例核对 | YM-020 / crates/yunova-server/src/media.rs::emby_item_counts | Shares filtered count helper with GET /Items; supports IsFavorite=false and IsPlayed true/false; integration pending / user scope, malformed UUID/type/year filters are guarded; database scenarios pending | cargo check only; no target Emby connection / Total and unplayed counts derive from the same scoped/filter predicate as the list result. | 候选实现（目标版本待核验） |
| GET /Items/File | getItemsFile | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Items/Filters | getItemsFilters | 待目标实例核对 | YM-023 / crates/yunova-server/src/media.rs::emby_item_filters_legacy | Returns available movie Genres, Tags candidate, and Years faceted by supported user/type/year/favorite/played filters; compile-only / Rejects cross-user and malformed type/genre/year filters; integration pending | cargo check only; no target Emby connection / OfficialRatings are empty because current media_items has no official rating column; Tags currently derives actor_names as a candidate mapping. | 候选实现（目标版本待核验） |
| GET /Items/Filters2 | getItemsFilters2 | 待目标实例核对 | YM-023 / crates/yunova-server/src/media.rs::emby_item_filters | Returns Name/Id genre pair candidates and Tags from supported metadata; compile-only / Rejects cross-user and malformed facet filters; integration pending | cargo check only; no target Emby connection / Studios empty because current media_items has no studio model; facet ID uses genre name as an explicitly provisional string. | 候选实现（目标版本待核验） |
| GET /Items/Prefixes | getItemsPrefixes | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Items/RemoteSearch/Apply/{Id} | postItemsRemotesearchApplyById | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Items/RemoteSearch/Book | postItemsRemotesearchBook | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Items/RemoteSearch/BoxSet | postItemsRemotesearchBoxset | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Items/RemoteSearch/Game | postItemsRemotesearchGame | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Items/RemoteSearch/Image | getItemsRemotesearchImage | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Items/RemoteSearch/Movie | postItemsRemotesearchMovie | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Items/RemoteSearch/MusicAlbum | postItemsRemotesearchMusicalbum | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Items/RemoteSearch/MusicArtist | postItemsRemotesearchMusicartist | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Items/RemoteSearch/MusicVideo | postItemsRemotesearchMusicvideo | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Items/RemoteSearch/Person | postItemsRemotesearchPerson | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Items/RemoteSearch/Series | postItemsRemotesearchSeries | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Items/RemoteSearch/Trailer | postItemsRemotesearchTrailer | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| DELETE /Items/{Id} | deleteItemsById | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Items/{Id}/Ancestors | getItemsByIdAncestors | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Items/{Id}/CriticReviews | getItemsByIdCriticreviews | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Items/{Id}/DeleteInfo | getItemsByIdDeleteinfo | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Items/{Id}/Download | getItemsByIdDownload | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Items/{Id}/ExternalIdInfos | getItemsByIdExternalidinfos | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Items/{Id}/File | getItemsByIdFile | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Items/{Id}/Images | getItemsByIdImages | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| DELETE /Items/{Id}/Images/{Type} | deleteItemsByIdImagesByType | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Items/{Id}/Images/{Type} | getItemsByIdImagesByType | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| HEAD /Items/{Id}/Images/{Type} | headItemsByIdImagesByType | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Items/{Id}/Images/{Type} | postItemsByIdImagesByType | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| DELETE /Items/{Id}/Images/{Type}/{Index} | deleteItemsByIdImagesByTypeByIndex | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Items/{Id}/Images/{Type}/{Index} | getItemsByIdImagesByTypeByIndex | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| HEAD /Items/{Id}/Images/{Type}/{Index} | headItemsByIdImagesByTypeByIndex | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Items/{Id}/Images/{Type}/{Index} | postItemsByIdImagesByTypeByIndex | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Items/{Id}/Images/{Type}/{Index}/Index | postItemsByIdImagesByTypeByIndexIndex | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Items/{Id}/Images/{Type}/{Index}/{Tag}/{Format}/{MaxWidth}/{MaxHeight}/{PercentPlayed}/{UnplayedCount} | getItemsByIdImagesByTypeByIndexByTagByFormatByMaxwidthByMaxheightByPercentplayedByUnplayedcount | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| HEAD /Items/{Id}/Images/{Type}/{Index}/{Tag}/{Format}/{MaxWidth}/{MaxHeight}/{PercentPlayed}/{UnplayedCount} | headItemsByIdImagesByTypeByIndexByTagByFormatByMaxwidthByMaxheightByPercentplayedByUnplayedcount | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Items/{Id}/InstantMix | getItemsByIdInstantmix | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Items/{Id}/PlaybackInfo | getItemsByIdPlaybackinfo | 待目标实例核对 | YM-008 / crates/yunova-server/src/playback/info.rs::emby_get_playback_info | crates/yunova-server/tests/playback_info.rs：GET 要求 UserId；playback_checkin.rs：opaque 映射 / crates/yunova-server/tests/playback_info.rs：能力不兼容、UserId 越权和缺失参数 | 本地 PostgreSQL 18.7 集成测试 / GET 返回片源但不创建会话；POST 仅在 IsPlayback 且能力允许时创建 alias | 候选实现（目标版本待核验） |
| POST /Items/{Id}/PlaybackInfo | postItemsByIdPlaybackinfo | 待目标实例核对 | YM-008 / crates/yunova-server/src/playback/info.rs::emby_post_playback_info | crates/yunova-server/tests/playback_info.rs：直放响应字段 / crates/yunova-server/tests/playback_info.rs：不兼容能力返回错误码 | 本地 PostgreSQL 18.7 集成测试 / 返回片源、runtime ticks、媒体流与直放候选信息 | 候选实现（目标版本待核验） |
| POST /Items/{Id}/Refresh | postItemsByIdRefresh | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Items/{Id}/RemoteImages | getItemsByIdRemoteimages | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Items/{Id}/RemoteImages/Download | postItemsByIdRemoteimagesDownload | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Items/{Id}/RemoteImages/Providers | getItemsByIdRemoteimagesProviders | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Items/{Id}/RemoteSearch/Subtitles/{Language} | getItemsByIdRemotesearchSubtitlesByLanguage | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Items/{Id}/RemoteSearch/Subtitles/{SubtitleId} | postItemsByIdRemotesearchSubtitlesBySubtitleid | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Items/{Id}/Similar | getItemsByIdSimilar | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Items/{Id}/ThemeMedia | getItemsByIdThememedia | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Items/{Id}/ThemeSongs | getItemsByIdThemesongs | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Items/{Id}/ThemeVideos | getItemsByIdThemevideos | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Items/{Id}/ThumbnailSet | getItemsByIdThumbnailset | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Items/{ItemId} | postItemsByItemid | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Items/{ItemId}/MetadataEditor | getItemsByItemidMetadataeditor | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Libraries/AvailableOptions | getLibrariesAvailableoptions | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Library/Media/Updated | postLibraryMediaUpdated | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Library/MediaFolders | getLibraryMediafolders | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Library/Movies/Added | postLibraryMoviesAdded | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Library/Movies/Updated | postLibraryMoviesUpdated | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Library/PhysicalPaths | getLibraryPhysicalpaths | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Library/Refresh | postLibraryRefresh | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Library/SelectableMediaFolders | getLibrarySelectablemediafolders | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Library/Series/Added | postLibrarySeriesAdded | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Library/Series/Updated | postLibrarySeriesUpdated | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| DELETE /Library/VirtualFolders | deleteLibraryVirtualfolders | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Library/VirtualFolders | getLibraryVirtualfolders | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Library/VirtualFolders | postLibraryVirtualfolders | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Library/VirtualFolders/LibraryOptions | postLibraryVirtualfoldersLibraryoptions | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Library/VirtualFolders/Name | postLibraryVirtualfoldersName | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| DELETE /Library/VirtualFolders/Paths | deleteLibraryVirtualfoldersPaths | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Library/VirtualFolders/Paths | postLibraryVirtualfoldersPaths | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Library/VirtualFolders/Paths/Update | postLibraryVirtualfoldersPathsUpdate | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /LiveStreams/Close | postLivestreamsClose | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /LiveStreams/MediaInfo | postLivestreamsMediainfo | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /LiveStreams/Open | postLivestreamsOpen | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| DELETE /LiveTv/ChannelMappingOptions | deleteLivetvChannelmappingoptions | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /LiveTv/ChannelMappingOptions | getLivetvChannelmappingoptions | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| HEAD /LiveTv/ChannelMappingOptions | headLivetvChannelmappingoptions | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| OPTIONS /LiveTv/ChannelMappingOptions | optionsLivetvChannelmappingoptions | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| PATCH /LiveTv/ChannelMappingOptions | patchLivetvChannelmappingoptions | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /LiveTv/ChannelMappingOptions | postLivetvChannelmappingoptions | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| PUT /LiveTv/ChannelMappingOptions | putLivetvChannelmappingoptions | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| TRACE /LiveTv/ChannelMappingOptions | traceLivetvChannelmappingoptions | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| DELETE /LiveTv/ChannelMappings | deleteLivetvChannelmappings | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /LiveTv/ChannelMappings | getLivetvChannelmappings | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| HEAD /LiveTv/ChannelMappings | headLivetvChannelmappings | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| OPTIONS /LiveTv/ChannelMappings | optionsLivetvChannelmappings | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| PATCH /LiveTv/ChannelMappings | patchLivetvChannelmappings | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /LiveTv/ChannelMappings | postLivetvChannelmappings | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| PUT /LiveTv/ChannelMappings | putLivetvChannelmappings | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| TRACE /LiveTv/ChannelMappings | traceLivetvChannelmappings | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /LiveTv/Channels | getLivetvChannels | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /LiveTv/Channels/{Id} | getLivetvChannelsById | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /LiveTv/GuideInfo | getLivetvGuideinfo | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /LiveTv/Info | getLivetvInfo | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| DELETE /LiveTv/ListingProviders | deleteLivetvListingproviders | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /LiveTv/ListingProviders | getLivetvListingproviders | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /LiveTv/ListingProviders | postLivetvListingproviders | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /LiveTv/ListingProviders/Available | getLivetvListingprovidersAvailable | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /LiveTv/ListingProviders/Default | getLivetvListingprovidersDefault | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /LiveTv/ListingProviders/Lineups | getLivetvListingprovidersLineups | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /LiveTv/ListingProviders/SchedulesDirect/Countries | getLivetvListingprovidersSchedulesdirectCountries | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /LiveTv/LiveRecordings/{Id}/stream | getLivetvLiverecordingsByIdStream | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /LiveTv/LiveStreamFiles/{Id}/stream.{Container} | getLivetvLivestreamfilesByIdByContainer | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /LiveTv/Programs | getLivetvPrograms | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /LiveTv/Programs | postLivetvPrograms | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /LiveTv/Programs/Recommended | getLivetvProgramsRecommended | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /LiveTv/Programs/{Id} | getLivetvProgramsById | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /LiveTv/Recordings | getLivetvRecordings | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /LiveTv/Recordings/Folders | getLivetvRecordingsFolders | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /LiveTv/Recordings/Groups | getLivetvRecordingsGroups | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /LiveTv/Recordings/Groups/{Id} | getLivetvRecordingsGroupsById | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /LiveTv/Recordings/Series | getLivetvRecordingsSeries | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| DELETE /LiveTv/Recordings/{Id} | deleteLivetvRecordingsById | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /LiveTv/Recordings/{Id} | getLivetvRecordingsById | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /LiveTv/SeriesTimers | getLivetvSeriestimers | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /LiveTv/SeriesTimers | postLivetvSeriestimers | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| DELETE /LiveTv/SeriesTimers/{Id} | deleteLivetvSeriestimersById | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /LiveTv/SeriesTimers/{Id} | getLivetvSeriestimersById | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /LiveTv/SeriesTimers/{Id} | postLivetvSeriestimersById | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /LiveTv/Timers | getLivetvTimers | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /LiveTv/Timers | postLivetvTimers | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /LiveTv/Timers/Defaults | getLivetvTimersDefaults | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| DELETE /LiveTv/Timers/{Id} | deleteLivetvTimersById | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /LiveTv/Timers/{Id} | getLivetvTimersById | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /LiveTv/Timers/{Id} | postLivetvTimersById | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| DELETE /LiveTv/TunerHosts | deleteLivetvTunerhosts | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /LiveTv/TunerHosts | getLivetvTunerhosts | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /LiveTv/TunerHosts | postLivetvTunerhosts | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /LiveTv/TunerHosts/Types | getLivetvTunerhostsTypes | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /LiveTv/Tuners/Discvover | getLivetvTunersDiscvover | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /LiveTv/Tuners/{Id}/Reset | postLivetvTunersByIdReset | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Localization/Countries | getLocalizationCountries | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Localization/Cultures | getLocalizationCultures | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Localization/Options | getLocalizationOptions | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Localization/ParentalRatings | getLocalizationParentalratings | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Movies/Recommendations | getMoviesRecommendations | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Movies/{Id}/Similar | getMoviesByIdSimilar | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /MusicGenres | getMusicgenres | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /MusicGenres/InstantMix | getMusicgenresInstantmix | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /MusicGenres/{Name} | getMusicgenresByName | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /MusicGenres/{Name}/Images/{Type} | getMusicgenresByNameImagesByType | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| HEAD /MusicGenres/{Name}/Images/{Type} | headMusicgenresByNameImagesByType | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /MusicGenres/{Name}/Images/{Type}/{Index} | getMusicgenresByNameImagesByTypeByIndex | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| HEAD /MusicGenres/{Name}/Images/{Type}/{Index} | headMusicgenresByNameImagesByTypeByIndex | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /MusicGenres/{Name}/InstantMix | getMusicgenresByNameInstantmix | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /News/Product | getNewsProduct | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Notification/SMTP/Test/{UserID} | postNotificationSMTPTestByUserid | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Notifications/Admin | postNotificationsAdmin | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Notifications/Services | getNotificationsServices | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Notifications/Types | getNotificationsTypes | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Notifications/{UserId} | getNotificationsByUserid | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Notifications/{UserId}/Read | postNotificationsByUseridRead | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Notifications/{UserId}/Summary | getNotificationsByUseridSummary | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Notifications/{UserId}/Unread | postNotificationsByUseridUnread | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /OfficialRatings | getOfficialratings | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Packages | getPackages | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Packages/Installed/{Name} | postPackagesInstalledByName | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| DELETE /Packages/Installing/{Id} | deletePackagesInstallingById | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Packages/Updates | getPackagesUpdates | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Packages/{Name} | getPackagesByName | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Persons | getPersons | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Persons/{Name} | getPersonsByName | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Persons/{Name}/Images/{Type} | getPersonsByNameImagesByType | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| HEAD /Persons/{Name}/Images/{Type} | headPersonsByNameImagesByType | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Persons/{Name}/Images/{Type}/{Index} | getPersonsByNameImagesByTypeByIndex | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| HEAD /Persons/{Name}/Images/{Type}/{Index} | headPersonsByNameImagesByTypeByIndex | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Playback/BitrateTest | getPlaybackBitratetest | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Playlists | postPlaylists | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Playlists/{Id}/InstantMix | getPlaylistsByIdInstantmix | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| DELETE /Playlists/{Id}/Items | deletePlaylistsByIdItems | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Playlists/{Id}/Items | getPlaylistsByIdItems | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Playlists/{Id}/Items | postPlaylistsByIdItems | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Playlists/{Id}/Items/{ItemId}/Move/{NewIndex} | postPlaylistsByIdItemsByItemidMoveByNewindex | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Plugins | getPlugins | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| DELETE /Plugins/{Id} | deletePluginsById | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Plugins/{Id}/Configuration | getPluginsByIdConfiguration | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Plugins/{Id}/Configuration | postPluginsByIdConfiguration | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Plugins/{Id}/Thumb | getPluginsByIdThumb | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Providers/Subtitles/Subtitles/{Id} | getProvidersSubtitlesSubtitlesById | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Reports/Activities | getReportsActivities | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Reports/Headers | getReportsHeaders | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Reports/Items | getReportsItems | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Reports/Items/Download | getReportsItemsDownload | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /ScheduledTasks | getScheduledtasks | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| DELETE /ScheduledTasks/Running/{Id} | deleteScheduledtasksRunningById | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /ScheduledTasks/Running/{Id} | postScheduledtasksRunningById | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /ScheduledTasks/{Id} | getScheduledtasksById | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /ScheduledTasks/{Id}/Triggers | postScheduledtasksByIdTriggers | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Search/Hints | getSearchHints | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Sessions | getSessions | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Sessions/Capabilities | postSessionsCapabilities | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Sessions/Capabilities/Full | postSessionsCapabilitiesFull | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Sessions/Logout | postSessionsLogout | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Sessions/Playing | postSessionsPlaying | 待目标实例核对 | YM-008 / crates/yunova-server/src/playback/checkin.rs::start | crates/yunova-server/tests/playback_checkin.rs：Playing 建立检查 / crates/yunova-server/tests/playback_checkin.rs：未知 alias、跨用户/设备及片源不匹配拒绝 | 本地 PostgreSQL 18.7 集成测试 / opaque PlaySessionId 仅在认证的 server/user/device 范围内解析 | 候选实现（目标版本待核验） |
| POST /Sessions/Playing/Ping | postSessionsPlayingPing | 待目标实例核对 | YM-008 / crates/yunova-server/src/playback/checkin.rs::ping | crates/yunova-server/tests/playback_checkin.rs：Ping 刷新会话活跃时间 / crates/yunova-server/tests/playback_checkin.rs：未知和停止会话拒绝 | 本地 PostgreSQL 18.7 集成测试 / Ping 仅更新当前认证 server/user/device 的活跃会话 | 候选实现（目标版本待核验） |
| POST /Sessions/Playing/Progress | postSessionsPlayingProgress | 待目标实例核对 | YM-008 / crates/yunova-server/src/playback/checkin.rs::progress | crates/yunova-server/tests/playback_checkin.rs：进度持久化与 ticks 单位转换 / crates/yunova-server/tests/playback_checkin.rs：未知 alias、跨用户/设备及片源不匹配拒绝 | 本地 PostgreSQL 18.7 集成测试 / position/duration ticks 转换为毫秒进度持久化 | 候选实现（目标版本待核验） |
| POST /Sessions/Playing/Stopped | postSessionsPlayingStopped | 待目标实例核对 | YM-008 / crates/yunova-server/src/playback/checkin.rs::stop | crates/yunova-server/tests/playback_checkin.rs：停止会话和 grant 撤销 / crates/yunova-server/tests/playback_checkin.rs：停止后不可恢复旧 alias | 本地 PostgreSQL 18.7 集成测试 / 会话完成、进度与 stream grant 撤销在同一事务内更新 | 候选实现（目标版本待核验） |
| POST /Sessions/{Id}/Command | postSessionsByIdCommand | 待目标实例核对 | YM-017 / crates/yunova-server/src/playback/checkin.rs::remote_command | 命令写入 emby_remote_commands durable queue，WebSocket 按 Emby GeneralCommand envelope 投递（待统一集成验证） / 目标会话不存在、跨用户与未授权请求拒绝（待统一集成验证） | 仅 cargo check --workspace --locked；集成验证按研发优先级暂缓 / session/user/device/server scoped queue；租约恢复、60 秒过期及已发送/过期记录保留 1 天后清理 | 候选实现（目标版本待核验） |
| POST /Sessions/{Id}/Command/{Command} | postSessionsByIdCommandByCommand | 待目标实例核对 | YM-017 / crates/yunova-server/src/playback/checkin.rs::remote_named_command | 命名 GeneralCommand 进入目标 session 队列（待统一集成验证） / 拒绝畸形命令及非活动/越权 session（待统一集成验证） | 仅 cargo check --workspace --locked；集成验证按研发优先级暂缓 / 通过 /embywebsocket 下发 MessageType=GeneralCommand | 候选实现（目标版本待核验） |
| POST /Sessions/{Id}/Message | postSessionsByIdMessage | 待目标实例核对 | YM-017 / crates/yunova-server/src/playback/checkin.rs::remote_message | DisplayMessage 参数映射 Header/Text/TimeoutMs 并入队（待统一集成验证） / 拒绝缺失/超长/非法参数（待统一集成验证） | 仅 cargo check --workspace --locked；集成验证按研发优先级暂缓 / 必填 Header/Text 映射为 DisplayMessage Arguments；可选 TimeoutMs；MessageType=GeneralCommand | 候选实现（目标版本待核验） |
| POST /Sessions/{Id}/Playing | postSessionsByIdPlaying | 待目标实例核对 | YM-017 / crates/yunova-server/src/playback/checkin.rs::remote_play | Play item ids、开始 ticks、source 和 stream index 按 Emby 字段封装并入队（待统一集成验证） / 拒绝空/越权/不可用 item 与非法 play command（待统一集成验证） | 仅 cargo check --workspace --locked；集成验证按研发优先级暂缓 / 远程目标为活动登录 session；播放项及 source 在当前 server 的在线可用版本内校验 | 候选实现（目标版本待核验） |
| POST /Sessions/{Id}/Playing/{Command} | postSessionsByIdPlayingByCommand | 待目标实例核对 | YM-017 / crates/yunova-server/src/playback/checkin.rs::remote_playstate | Playstate Command 与 SeekPositionTicks 按 Emby wire envelope 入队（待统一集成验证） / 拒绝路径与 body command 冲突、非法命令和负 seek ticks（待统一集成验证） | 仅 cargo check --workspace --locked；集成验证按研发优先级暂缓 / MessageType=Playstate；无客户端 ack/correlation 的官方文档依据 | 候选实现（目标版本待核验） |
| POST /Sessions/{Id}/System/{Command} | postSessionsByIdSystemByCommand | 待目标实例核对 | YM-017 / crates/yunova-server/src/playback/checkin.rs::remote_system_command | 系统命令封装为 GeneralCommand 并进入目标 session 队列（待统一集成验证） / 拒绝畸形命令及非活动/越权 session（待统一集成验证） | 仅 cargo check --workspace --locked；集成验证按研发优先级暂缓 / 按目标 session 投递，不再覆盖 playback_sessions 单槽字段 | 候选实现（目标版本待核验） |
| DELETE /Sessions/{Id}/Users/{UserId} | deleteSessionsByIdUsersByUserid | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Sessions/{Id}/Users/{UserId} | postSessionsByIdUsersByUserid | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Sessions/{Id}/Viewing | postSessionsByIdViewing | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Shows/NextUp | getShowsNextup | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Shows/Upcoming | getShowsUpcoming | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Shows/{Id}/Episodes | getShowsByIdEpisodes | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Shows/{Id}/Seasons | getShowsByIdSeasons | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Shows/{Id}/Similar | getShowsByIdSimilar | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Songs/{Id}/InstantMix | getSongsByIdInstantmix | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Studios | getStudios | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Studios/{Name} | getStudiosByName | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Studios/{Name}/Images/{Type} | getStudiosByNameImagesByType | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| HEAD /Studios/{Name}/Images/{Type} | headStudiosByNameImagesByType | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Studios/{Name}/Images/{Type}/{Index} | getStudiosByNameImagesByTypeByIndex | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| HEAD /Studios/{Name}/Images/{Type}/{Index} | headStudiosByNameImagesByTypeByIndex | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /SubtitleCodecs | getSubtitlecodecs | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Sync/Data | postSyncData | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Sync/Items/Cancel | postSyncItemsCancel | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Sync/Items/Ready | getSyncItemsReady | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Sync/JobItems | getSyncJobitems | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| DELETE /Sync/JobItems/{Id} | deleteSyncJobitemsById | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Sync/JobItems/{Id}/AdditionalFiles | getSyncJobitemsByIdAdditionalfiles | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Sync/JobItems/{Id}/Enable | postSyncJobitemsByIdEnable | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Sync/JobItems/{Id}/File | getSyncJobitemsByIdFile | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Sync/JobItems/{Id}/MarkForRemoval | postSyncJobitemsByIdMarkforremoval | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Sync/JobItems/{Id}/Transferred | postSyncJobitemsByIdTransferred | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Sync/JobItems/{Id}/UnmarkForRemoval | postSyncJobitemsByIdUnmarkforremoval | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Sync/Jobs | getSyncJobs | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Sync/Jobs | postSyncJobs | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| DELETE /Sync/Jobs/{Id} | deleteSyncJobsById | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Sync/Jobs/{Id} | getSyncJobsById | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Sync/Jobs/{Id} | postSyncJobsById | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Sync/OfflineActions | postSyncOfflineactions | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Sync/Options | getSyncOptions | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Sync/Targets | getSyncTargets | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Sync/{ItemId}/Status | postSyncByItemidStatus | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| DELETE /Sync/{TargetId}/Items | deleteSyncByTargetidItems | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /System/ActivityLog/Entries | getSystemActivitylogEntries | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /System/Configuration | getSystemConfiguration | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /System/Configuration | postSystemConfiguration | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /System/Configuration/{Key} | getSystemConfigurationByKey | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /System/Configuration/{Key} | postSystemConfigurationByKey | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /System/Endpoint | getSystemEndpoint | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /System/Info | getSystemInfo | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /System/Info/Public | getSystemInfoPublic | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /System/Logs | getSystemLogs | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /System/Logs/Log | getSystemLogsLog | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /System/Ping | getSystemPing | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /System/Ping | postSystemPing | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /System/Restart | postSystemRestart | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /System/Shutdown | postSystemShutdown | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /System/WakeOnLanInfo | getSystemWakeonlaninfo | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Tags | getTags | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Trailers | getTrailers | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Trailers/{Id}/Similar | getTrailersByIdSimilar | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Users | getUsers | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Users/AuthenticateByName | postUsersAuthenticatebyname | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Users/ForgotPassword | postUsersForgotpassword | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Users/ForgotPassword/Pin | postUsersForgotpasswordPin | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Users/New | postUsersNew | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Users/Public | getUsersPublic | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| DELETE /Users/{Id} | deleteUsersById | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Users/{Id} | getUsersById | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Users/{Id} | postUsersById | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Users/{Id}/Authenticate | postUsersByIdAuthenticate | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Users/{Id}/Configuration | postUsersByIdConfiguration | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| DELETE /Users/{Id}/Connect/Link | deleteUsersByIdConnectLink | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Users/{Id}/Connect/Link | postUsersByIdConnectLink | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Users/{Id}/EasyPassword | postUsersByIdEasypassword | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| DELETE /Users/{Id}/Images/{Type} | deleteUsersByIdImagesByType | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Users/{Id}/Images/{Type} | getUsersByIdImagesByType | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| HEAD /Users/{Id}/Images/{Type} | headUsersByIdImagesByType | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Users/{Id}/Images/{Type} | postUsersByIdImagesByType | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| DELETE /Users/{Id}/Images/{Type}/{Index} | deleteUsersByIdImagesByTypeByIndex | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Users/{Id}/Images/{Type}/{Index} | getUsersByIdImagesByTypeByIndex | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| HEAD /Users/{Id}/Images/{Type}/{Index} | headUsersByIdImagesByTypeByIndex | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Users/{Id}/Images/{Type}/{Index} | postUsersByIdImagesByTypeByIndex | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Users/{Id}/Password | postUsersByIdPassword | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Users/{Id}/Policy | postUsersByIdPolicy | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| DELETE /Users/{UserId}/FavoriteItems/{Id} | deleteUsersByUseridFavoriteitemsById | 待目标实例核对 | YM-019 / crates/yunova-server/src/media.rs::emby_unmark_favorite | Returns UserItemDataDto after user-scoped favorite update; integration pending / Rejects cross-user, cross-server, missing item and non-available video; integration pending | cargo check only; no target Emby connection / Reuses user_favorites/user_item_data/playback_progress and queues UserDataChanged in the same transaction | 候选实现（目标版本待核验） |
| POST /Users/{UserId}/FavoriteItems/{Id} | postUsersByUseridFavoriteitemsById | 待目标实例核对 | YM-019 / crates/yunova-server/src/media.rs::emby_mark_favorite | Returns UserItemDataDto after user-scoped favorite update; integration pending / Rejects cross-user, cross-server, missing item and non-available video; integration pending | cargo check only; no target Emby connection / Reuses user_favorites/user_item_data/playback_progress and queues UserDataChanged in the same transaction | 候选实现（目标版本待核验） |
| GET /Users/{UserId}/GroupingOptions | getUsersByUseridGroupingoptions | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Users/{UserId}/Items | getUsersByUseridItems | 待目标实例核对 | YM-020 / crates/yunova-server/src/media.rs::emby_user_list_items | Delegates to shared filtered item list and returns actual current-user UserData; compile-only verification / Requires path UserId to match authenticated user; DB/HTTP integration pending | cargo check only; no target Emby connection / Reuses shared Items filters, paging and batched per-item state; user path cannot read another user. | 候选实现（目标版本待核验） |
| GET /Users/{UserId}/Items/Latest | getUsersByUseridItemsLatest | 待目标实例核对 | YM-022 / crates/yunova-server/src/media.rs::emby_user_latest_items | Reads latest distinct available video items with user state; compile-only verification / Rejects cross-user and malformed item type filters; folder hierarchy remains unsupported | cargo check only; no target Emby connection / Single SQL query deduplicates item versions, orders by created_at, and supports Limit, Include/ExcludeItemTypes, IsPlayed, and EnableUserData. | 候选实现（目标版本待核验） |
| GET /Users/{UserId}/Items/Resume | getUsersByUseridItemsResume | 待目标实例核对 | YM-021 / crates/yunova-server/src/media.rs::emby_user_resume_items | cargo check passed; SQL returns current-user partial playback rows ordered by position, paginated with total window count; no integration run / Rejects cross-user, malformed UUID filters and Min/MaxResumePct outside 0–100 or min greater than max; no HTTP run | cargo check only; no target Emby connection / Scoped to server/user and online available video; Min/MaxResumePct and basic Include/ExcludeItemTypes, Ids, IsFavorite, IsPlayed filters. Parent/folder and remaining Emby parameters not covered. | 候选实现（目标版本待核验） |
| GET /Users/{UserId}/Items/Root | getUsersByUseridItemsRoot | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Users/{UserId}/Items/{Id} | getUsersByUseridItemsById | 待目标实例核对 | YM-018 / crates/yunova-server/src/media.rs::emby_user_item | UserId-scoped BaseItemDto and UserData fields compiled; integration not run / cross-user, cross-server, missing item and unavailable media are rejected; integration pending | cargo check only; no target Emby connection / reuses media_items, user_item_data, playback_progress and user_favorites; builds PascalCase BaseItemDto/UserData candidate | 候选实现（目标版本待核验） |
| GET /Users/{UserId}/Items/{Id}/Intros | getUsersByUseridItemsByIdIntros | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Users/{UserId}/Items/{Id}/LocalTrailers | getUsersByUseridItemsByIdLocaltrailers | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| DELETE /Users/{UserId}/Items/{Id}/Rating | deleteUsersByUseridItemsByIdRating | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Users/{UserId}/Items/{Id}/Rating | postUsersByUseridItemsByIdRating | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Users/{UserId}/Items/{Id}/SpecialFeatures | getUsersByUseridItemsByIdSpecialfeatures | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| DELETE /Users/{UserId}/PlayedItems/{Id} | deleteUsersByUseridPlayeditemsById | 待目标实例核对 | YM-008 / crates/yunova-server/src/playback/checkin.rs::mark_unplayed | crates/yunova-server/tests/playback_checkin.rs：Unplayed 响应 / crates/yunova-server/tests/playback_checkin.rs：用户和媒体项目 server scope | 本地 PostgreSQL 18.7 集成测试 / 在认证用户和 server 范围内清除 PlayedItems | 候选实现（目标版本待核验） |
| POST /Users/{UserId}/PlayedItems/{Id} | postUsersByUseridPlayeditemsById | 待目标实例核对 | YM-008 / crates/yunova-server/src/playback/checkin.rs::mark_played | crates/yunova-server/tests/playback_checkin.rs：PlayedItems 与 DatePlayed 响应 / crates/yunova-server/tests/playback_checkin.rs：无效日期与越权字段拒绝 | 本地 PostgreSQL 18.7 集成测试 / DatePlayed 按 yyyyMMddHHmmss 解析；目标版本时区语义待核验 | 候选实现（目标版本待核验） |
| DELETE /Users/{UserId}/PlayingItems/{Id} | deleteUsersByUseridPlayingitemsById | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Users/{UserId}/PlayingItems/{Id} | postUsersByUseridPlayingitemsById | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Users/{UserId}/PlayingItems/{Id}/Progress | postUsersByUseridPlayingitemsByIdProgress | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Users/{UserId}/Suggestions | getUsersByUseridSuggestions | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Users/{UserId}/Views | getUsersByUseridViews | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /VideoCodecs | getVideocodecs | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| DELETE /Videos/ActiveEncodings | deleteVideosActiveencodings | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /Videos/MergeVersions | postVideosMergeversions | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Videos/{Id}/AdditionalParts | getVideosByIdAdditionalparts | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| DELETE /Videos/{Id}/AlternateSources | deleteVideosByIdAlternatesources | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| DELETE /Videos/{Id}/Subtitles/{Index} | deleteVideosByIdSubtitlesByIndex | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Videos/{Id}/hls/{PlaylistId}/{SegmentId}.{SegmentContainer} | getVideosByIdHlsByPlaylistidBySegmentidBySegmentcontainer | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Videos/{Id}/hls1/{PlaylistId}/{SegmentId}.{SegmentContainer} | getVideosByIdHls1ByPlaylistidBySegmentidBySegmentcontainer | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| HEAD /Videos/{Id}/hls1/{PlaylistId}/{SegmentId}.{SegmentContainer} | headVideosByIdHls1ByPlaylistidBySegmentidBySegmentcontainer | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Videos/{Id}/index.bif | getVideosByIdIndexBif | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Videos/{Id}/live.m3u8 | getVideosByIdLiveM3u8 | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Videos/{Id}/main.m3u8 | getVideosByIdMainM3u8 | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Videos/{Id}/master.m3u8 | getVideosByIdMasterM3u8 | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| HEAD /Videos/{Id}/master.m3u8 | headVideosByIdMasterM3u8 | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Videos/{Id}/stream | getVideosByIdStream | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| HEAD /Videos/{Id}/stream | headVideosByIdStream | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Videos/{Id}/stream.{Container} | getVideosByIdByContainer | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| HEAD /Videos/{Id}/stream.{Container} | headVideosByIdByContainer | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Videos/{Id}/subtitles.m3u8 | getVideosByIdSubtitlesM3u8 | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Videos/{Id}/{MediaSourceId}/Subtitles/{Index}/Stream.{Format} | getVideosByIdByMediasourceidSubtitlesByIndexByFormat | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Videos/{Id}/{MediaSourceId}/Subtitles/{Index}/{StartPositionTicks}/Stream.{Format} | getVideosByIdByMediasourceidSubtitlesByIndexByStartpositionticksByFormat | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /Years | getYears | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /openapi | getOpenapi | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /openapi.json | getOpenapiJson | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /swagger | getSwagger | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /swagger.json | getSwaggerJson | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /user_usage_stats/DurationHistogramReport | getUserUsageStatsDurationhistogramreport | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /user_usage_stats/HourlyReport | getUserUsageStatsHourlyreport | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /user_usage_stats/MoviesReport | getUserUsageStatsMoviesreport | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /user_usage_stats/PlayActivity | getUserUsageStatsPlayactivity | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /user_usage_stats/TvShowsReport | getUserUsageStatsTvshowsreport | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /user_usage_stats/UserPlaylist | getUserUsageStatsUserplaylist | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /user_usage_stats/import_backup | postUserUsageStatsImportBackup | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /user_usage_stats/load_backup | getUserUsageStatsLoadBackup | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /user_usage_stats/process_list | getUserUsageStatsProcessList | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /user_usage_stats/resource_usage | getUserUsageStatsResourceUsage | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /user_usage_stats/save_backup | getUserUsageStatsSaveBackup | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /user_usage_stats/session_list | getUserUsageStatsSessionList | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| POST /user_usage_stats/submit_custom_query | postUserUsageStatsSubmitCustomQuery | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /user_usage_stats/type_filter_list | getUserUsageStatsTypeFilterList | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /user_usage_stats/user_activity | getUserUsageStatsUserActivity | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /user_usage_stats/user_list | getUserUsageStatsUserList | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /user_usage_stats/user_manage/{Action}/{Id} | getUserUsageStatsUserManageByActionById | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /user_usage_stats/{BreakdownType}/BreakdownReport | getUserUsageStatsByBreakdowntypeBreakdownreport | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /user_usage_stats/{UserID}/{Date}/GetItems | getUserUsageStatsByUseridByDateGetitems | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /web/ConfigurationPage | getWebConfigurationpage | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |
| GET /web/ConfigurationPages | getWebConfigurationpages | 待目标实例核对 | 未分配 / 无 | 无 / 无 | 未运行 / 无 | 未实现 |

## WebSocket（非完整消息枚举）

| 标识 | 行为 | 方向 | 实现 YM/位置 | 正向/异常测试 | 环境/证据 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| WS-CONNECT | 连接、认证、订阅与重连 | 双向 | YM-017 / crates/yunova-server/src/emby_ws.rs::upgrade | cargo check 通过；WebSocket session/device/token 绑定代码已实现 / 拒绝 deviceId/token/session 不匹配；集成场景待验证 | 编译检查；未连接目标 Emby / query api_key 与 deviceId 绑定当前登录 session；不假设 undocumented keepalive；不代表真实客户端互通 | 候选实现（目标版本待核验） |
| WS-ENVELOPE | MessageType/Data 信封与错误处理 | 双向 | YM-017 / crates/yunova-server/src/emby_ws.rs::Envelope | MessageType/Data PascalCase JSON envelope 编译通过；实际帧待验证 / 消息大小上限 16 KiB；格式/帧异常断开 | 编译检查；未连接目标 Emby / 只按公开 WebSocket 文档实现 server-to-client envelope；完整事件枚举未知 | 候选实现（目标版本待核验） |
| WS-EVENTS | UserDataChanged 用户数据事件；库结构事件待实现 | 服务端→客户端 | YM-017 / crates/yunova-server/src/emby_ws.rs::user_data_changed_event | UserDataChanged payload is derived from committed user state; no integration run / event enqueue is transaction-scoped and targets only active authenticated user sessions; integration pending | 编译检查；未连接目标 Emby / favorites, watched state, and completed playback enqueue per-session UserDataChanged; library events remain unimplemented | 候选实现（目标版本待核验） |
| WS-COMMANDS | 播放与遥控命令（命令枚举未知） | 服务端→客户端 | YM-017 / crates/yunova-server/src/playback/checkin.rs::enqueue_remote_command | Emby remote command/play/playstate HTTP handlers compile; no integration run / session/server/user/device scoping and capability checks in place; integration pending | 编译检查；未连接目标 Emby / Play/Playstate/GeneralCommand are server-to-client; no ack/correlation protocol defined in public doc | 候选实现（目标版本待核验） |

## 流媒体（非完整行为枚举）

| 标识 | 行为 | 方向 | 实现 YM/位置 | 正向/异常测试 | 环境/证据 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| MEDIA-RANGE | Range/206/416、拖动与缓存头 | HTTP 媒体传输 | 未分配 / 无 | 无 / 无 | 待目标实例核对 / 无 | 未实现 |
| MEDIA-DIRECT | 直放、HEAD、Content-Type 与连接取消 | HTTP 媒体传输 | 未分配 / 无 | 无 / 无 | 待目标实例核对 / 无 | 未实现 |
| MEDIA-REMUX | 重封装与音轨选择 | HTTP 媒体传输 | 未分配 / 无 | 无 / 无 | 待目标实例核对 / 无 | 未实现 |
| MEDIA-TRANSCODE | 转码协商、失败回退与停止清理 | HTTP 媒体传输 | 未分配 / 无 | 无 / 无 | 待目标实例核对 / 无 | 未实现 |
| MEDIA-HLS | HLS 清单、分片、鉴权与时序 | HTTP 媒体传输 | 未分配 / 无 | 无 / 无 | 待目标实例核对 / 无 | 未实现 |
| MEDIA-SUBTITLE | 字幕格式、时间戳、切换与编码 | HTTP 媒体传输 | 未分配 / 无 | 无 / 无 | 待目标实例核对 / 无 | 未实现 |
