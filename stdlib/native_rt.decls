declare void @llvm.lifetime.start.p0(i64 immarg, ptr nocapture) #1001
declare noalias noundef ptr @malloc(i64 noundef) local_unnamed_addr #1002
declare noalias noundef ptr @calloc(i64 noundef, i64 noundef) local_unnamed_addr #1003
declare void @llvm.lifetime.end.p0(i64 immarg, ptr nocapture) #1001
declare void @free(ptr allocptr nocapture noundef) local_unnamed_addr #1007
declare i64 @strlen(ptr nocapture noundef) local_unnamed_addr #1009
declare void @llvm.memcpy.p0.p0.i64(ptr noalias nocapture writeonly, ptr noalias nocapture readonly, i64, i1 immarg) #1010
declare i32 @strcmp(ptr nocapture noundef, ptr nocapture noundef) local_unnamed_addr #1009
declare noalias noundef ptr @realloc(ptr allocptr nocapture noundef, i64 noundef) local_unnamed_addr #1020
declare i64 @llvm.smax.i64(i64, i64) #1021
declare void @llvm.memset.p0.i64(ptr nocapture writeonly, i8, i64, i1 immarg) #1022
