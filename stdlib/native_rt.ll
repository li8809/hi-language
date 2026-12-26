%struct.HDict = type { i64, i64, i64, ptr, ptr, ptr }
%struct.HSBuf = type { i64, i64, ptr }
%struct.HiClosure = type { ptr, ptr }
%struct.HiResult = type { i64, i64, i64, ptr, i64, i64, ptr }

@.str = private unnamed_addr constant [1 x i8] zeroinitializer, align 1

define dso_local noalias noundef ptr @hi_dict_new(i64 noundef %0) local_unnamed_addr #1000 {
  %2 = tail call i64 @llvm.smax.i64(i64 %0, i64 8)
  br label %3

3:                                                ; preds = %3, %1
  %4 = phi i64 [ 8, %1 ], [ %6, %3 ]
  %5 = icmp slt i64 %4, %2
  %6 = shl i64 %4, 1
  br i1 %5, label %3, label %7

7:                                                ; preds = %3
  %8 = tail call noalias dereferenceable_or_null(48) ptr @malloc(i64 noundef 48) #1023
  store i64 %4, ptr %8, align 8
  %9 = getelementptr inbounds %struct.HDict, ptr %8, i64 0, i32 1
  %10 = tail call noalias ptr @calloc(i64 noundef %4, i64 noundef 8) #1024
  %11 = getelementptr inbounds %struct.HDict, ptr %8, i64 0, i32 3
  tail call void @llvm.memset.p0.i64(ptr noundef nonnull align 8 dereferenceable(16) %9, i8 0, i64 16, i1 false)
  store ptr %10, ptr %11, align 8
  %12 = tail call noalias ptr @calloc(i64 noundef %4, i64 noundef 8) #1024
  %13 = getelementptr inbounds %struct.HDict, ptr %8, i64 0, i32 4
  store ptr %12, ptr %13, align 8
  %14 = tail call noalias ptr @calloc(i64 noundef %4, i64 noundef 8) #1024
  %15 = getelementptr inbounds %struct.HDict, ptr %8, i64 0, i32 5
  store ptr %14, ptr %15, align 8
  ret ptr %8
}





define dso_local i64 @hi_dict_len(ptr nocapture noundef readonly %0) local_unnamed_addr #1004 {
  %2 = getelementptr inbounds %struct.HDict, ptr %0, i64 0, i32 1
  %3 = load i64, ptr %2, align 8
  ret i64 %3
}

define dso_local i64 @hi_dict_cap(ptr nocapture noundef readonly %0) local_unnamed_addr #1004 {
  %2 = load i64, ptr %0, align 8
  ret i64 %2
}

define dso_local i64 @hi_dict_used(ptr nocapture noundef readonly %0) local_unnamed_addr #1004 {
  %2 = getelementptr inbounds %struct.HDict, ptr %0, i64 0, i32 1
  %3 = load i64, ptr %2, align 8
  ret i64 %3
}

define dso_local i64 @hi_dict_has(ptr nocapture noundef readonly %0, ptr nocapture noundef readonly %1) local_unnamed_addr #1005 {
  %3 = load i8, ptr %1, align 1
  %4 = icmp eq i8 %3, 0
  br i1 %4, label %15, label %5

5:                                                ; preds = %2, %5
  %6 = phi i8 [ %13, %5 ], [ %3, %2 ]
  %7 = phi i64 [ %12, %5 ], [ 1469598103934665603, %2 ]
  %8 = phi ptr [ %9, %5 ], [ %1, %2 ]
  %9 = getelementptr inbounds i8, ptr %8, i64 1
  %10 = zext i8 %6 to i64
  %11 = xor i64 %7, %10
  %12 = mul i64 %11, 1099511628211
  %13 = load i8, ptr %9, align 1
  %14 = icmp eq i8 %13, 0
  br i1 %14, label %15, label %5

15:                                               ; preds = %5, %2
  %16 = phi i64 [ 1469598103934665603, %2 ], [ %12, %5 ]
  %17 = load i64, ptr %0, align 8
  %18 = add nsw i64 %17, -1
  %19 = and i64 %18, %16
  %20 = getelementptr inbounds %struct.HDict, ptr %0, i64 0, i32 3
  %21 = load ptr, ptr %20, align 8
  %22 = getelementptr inbounds %struct.HDict, ptr %0, i64 0, i32 5
  br label %23

23:                                               ; preds = %45, %15
  %24 = phi i64 [ %19, %15 ], [ %48, %45 ]
  %25 = phi i64 [ -1, %15 ], [ %46, %45 ]
  %26 = getelementptr inbounds ptr, ptr %21, i64 %24
  %27 = load ptr, ptr %26, align 8
  %28 = ptrtoint ptr %27 to i64
  switch i64 %28, label %37 [
    i64 0, label %29
    i64 1, label %34
  ]

29:                                               ; preds = %23
  %30 = icmp slt i64 %25, 0
  %31 = select i1 %30, i64 %24, i64 %25
  %32 = getelementptr inbounds ptr, ptr %21, i64 %31
  %33 = load ptr, ptr %32, align 8
  br label %49

34:                                               ; preds = %23
  %35 = icmp slt i64 %25, 0
  %36 = select i1 %35, i64 %24, i64 %25
  br label %45

37:                                               ; preds = %23
  %38 = load ptr, ptr %22, align 8
  %39 = getelementptr inbounds i64, ptr %38, i64 %24
  %40 = load i64, ptr %39, align 8
  %41 = icmp eq i64 %40, %16
  br i1 %41, label %42, label %45

42:                                               ; preds = %37
  %43 = tail call i32 @strcmp(ptr noundef nonnull dereferenceable(1) %27, ptr noundef nonnull dereferenceable(1) %1) #1025
  %44 = icmp eq i32 %43, 0
  br i1 %44, label %49, label %45

45:                                               ; preds = %42, %37, %34
  %46 = phi i64 [ %25, %42 ], [ %25, %37 ], [ %36, %34 ]
  %47 = add nsw i64 %24, 1
  %48 = and i64 %47, %18
  br label %23

49:                                               ; preds = %42, %29
  %50 = phi ptr [ %33, %29 ], [ %27, %42 ]
  %51 = icmp ne ptr %50, null
  %52 = icmp ne ptr %50, inttoptr (i64 1 to ptr)
  %53 = and i1 %51, %52
  %54 = zext i1 %53 to i64
  ret i64 %54
}

define dso_local ptr @hi_dict_get(ptr nocapture noundef readonly %0, ptr nocapture noundef readonly %1) local_unnamed_addr #1005 {
  %3 = load i8, ptr %1, align 1
  %4 = icmp eq i8 %3, 0
  br i1 %4, label %15, label %5

5:                                                ; preds = %2, %5
  %6 = phi i8 [ %13, %5 ], [ %3, %2 ]
  %7 = phi i64 [ %12, %5 ], [ 1469598103934665603, %2 ]
  %8 = phi ptr [ %9, %5 ], [ %1, %2 ]
  %9 = getelementptr inbounds i8, ptr %8, i64 1
  %10 = zext i8 %6 to i64
  %11 = xor i64 %7, %10
  %12 = mul i64 %11, 1099511628211
  %13 = load i8, ptr %9, align 1
  %14 = icmp eq i8 %13, 0
  br i1 %14, label %15, label %5

15:                                               ; preds = %5, %2
  %16 = phi i64 [ 1469598103934665603, %2 ], [ %12, %5 ]
  %17 = load i64, ptr %0, align 8
  %18 = add nsw i64 %17, -1
  %19 = and i64 %18, %16
  %20 = getelementptr inbounds %struct.HDict, ptr %0, i64 0, i32 3
  %21 = load ptr, ptr %20, align 8
  %22 = getelementptr inbounds %struct.HDict, ptr %0, i64 0, i32 5
  br label %23

23:                                               ; preds = %45, %15
  %24 = phi i64 [ %19, %15 ], [ %48, %45 ]
  %25 = phi i64 [ -1, %15 ], [ %46, %45 ]
  %26 = getelementptr inbounds ptr, ptr %21, i64 %24
  %27 = load ptr, ptr %26, align 8
  %28 = ptrtoint ptr %27 to i64
  switch i64 %28, label %37 [
    i64 0, label %29
    i64 1, label %34
  ]

29:                                               ; preds = %23
  %30 = icmp slt i64 %25, 0
  %31 = select i1 %30, i64 %24, i64 %25
  %32 = getelementptr inbounds ptr, ptr %21, i64 %31
  %33 = load ptr, ptr %32, align 8
  br label %49

34:                                               ; preds = %23
  %35 = icmp slt i64 %25, 0
  %36 = select i1 %35, i64 %24, i64 %25
  br label %45

37:                                               ; preds = %23
  %38 = load ptr, ptr %22, align 8
  %39 = getelementptr inbounds i64, ptr %38, i64 %24
  %40 = load i64, ptr %39, align 8
  %41 = icmp eq i64 %40, %16
  br i1 %41, label %42, label %45

42:                                               ; preds = %37
  %43 = tail call i32 @strcmp(ptr noundef nonnull dereferenceable(1) %27, ptr noundef nonnull dereferenceable(1) %1) #1025
  %44 = icmp eq i32 %43, 0
  br i1 %44, label %49, label %45

45:                                               ; preds = %42, %37, %34
  %46 = phi i64 [ %25, %42 ], [ %25, %37 ], [ %36, %34 ]
  %47 = add nsw i64 %24, 1
  %48 = and i64 %47, %18
  br label %23

49:                                               ; preds = %42, %29
  %50 = phi ptr [ %33, %29 ], [ %27, %42 ]
  %51 = phi i64 [ %31, %29 ], [ %24, %42 ]
  %52 = icmp ult ptr %50, inttoptr (i64 2 to ptr)
  br i1 %52, label %58, label %53

53:                                               ; preds = %49
  %54 = getelementptr inbounds %struct.HDict, ptr %0, i64 0, i32 4
  %55 = load ptr, ptr %54, align 8
  %56 = getelementptr inbounds ptr, ptr %55, i64 %51
  %57 = load ptr, ptr %56, align 8
  br label %58

58:                                               ; preds = %49, %53
  %59 = phi ptr [ %57, %53 ], [ @.str, %49 ]
  ret ptr %59
}

define dso_local ptr @hi_dict_get_or(ptr nocapture noundef readonly %0, ptr nocapture noundef readonly %1, ptr noundef readnone %2) local_unnamed_addr #1005 {
  %4 = load i8, ptr %1, align 1
  %5 = icmp eq i8 %4, 0
  br i1 %5, label %16, label %6

6:                                                ; preds = %3, %6
  %7 = phi i8 [ %14, %6 ], [ %4, %3 ]
  %8 = phi i64 [ %13, %6 ], [ 1469598103934665603, %3 ]
  %9 = phi ptr [ %10, %6 ], [ %1, %3 ]
  %10 = getelementptr inbounds i8, ptr %9, i64 1
  %11 = zext i8 %7 to i64
  %12 = xor i64 %8, %11
  %13 = mul i64 %12, 1099511628211
  %14 = load i8, ptr %10, align 1
  %15 = icmp eq i8 %14, 0
  br i1 %15, label %16, label %6

16:                                               ; preds = %6, %3
  %17 = phi i64 [ 1469598103934665603, %3 ], [ %13, %6 ]
  %18 = load i64, ptr %0, align 8
  %19 = add nsw i64 %18, -1
  %20 = and i64 %19, %17
  %21 = getelementptr inbounds %struct.HDict, ptr %0, i64 0, i32 3
  %22 = load ptr, ptr %21, align 8
  %23 = getelementptr inbounds %struct.HDict, ptr %0, i64 0, i32 5
  br label %24

24:                                               ; preds = %46, %16
  %25 = phi i64 [ %20, %16 ], [ %49, %46 ]
  %26 = phi i64 [ -1, %16 ], [ %47, %46 ]
  %27 = getelementptr inbounds ptr, ptr %22, i64 %25
  %28 = load ptr, ptr %27, align 8
  %29 = ptrtoint ptr %28 to i64
  switch i64 %29, label %38 [
    i64 0, label %30
    i64 1, label %35
  ]

30:                                               ; preds = %24
  %31 = icmp slt i64 %26, 0
  %32 = select i1 %31, i64 %25, i64 %26
  %33 = getelementptr inbounds ptr, ptr %22, i64 %32
  %34 = load ptr, ptr %33, align 8
  br label %50

35:                                               ; preds = %24
  %36 = icmp slt i64 %26, 0
  %37 = select i1 %36, i64 %25, i64 %26
  br label %46

38:                                               ; preds = %24
  %39 = load ptr, ptr %23, align 8
  %40 = getelementptr inbounds i64, ptr %39, i64 %25
  %41 = load i64, ptr %40, align 8
  %42 = icmp eq i64 %41, %17
  br i1 %42, label %43, label %46

43:                                               ; preds = %38
  %44 = tail call i32 @strcmp(ptr noundef nonnull dereferenceable(1) %28, ptr noundef nonnull dereferenceable(1) %1) #1025
  %45 = icmp eq i32 %44, 0
  br i1 %45, label %50, label %46

46:                                               ; preds = %43, %38, %35
  %47 = phi i64 [ %26, %43 ], [ %26, %38 ], [ %37, %35 ]
  %48 = add nsw i64 %25, 1
  %49 = and i64 %48, %19
  br label %24

50:                                               ; preds = %43, %30
  %51 = phi ptr [ %34, %30 ], [ %28, %43 ]
  %52 = phi i64 [ %32, %30 ], [ %25, %43 ]
  %53 = icmp ult ptr %51, inttoptr (i64 2 to ptr)
  br i1 %53, label %59, label %54

54:                                               ; preds = %50
  %55 = getelementptr inbounds %struct.HDict, ptr %0, i64 0, i32 4
  %56 = load ptr, ptr %55, align 8
  %57 = getelementptr inbounds ptr, ptr %56, i64 %52
  %58 = load ptr, ptr %57, align 8
  br label %59

59:                                               ; preds = %50, %54
  %60 = phi ptr [ %58, %54 ], [ %2, %50 ]
  ret ptr %60
}

define dso_local noundef ptr @hi_dict_put(ptr noundef returned %0, ptr nocapture noundef readonly %1, ptr nocapture noundef readonly %2) local_unnamed_addr #1006 {
  %4 = load i8, ptr %1, align 1
  %5 = icmp eq i8 %4, 0
  br i1 %5, label %16, label %6

6:                                                ; preds = %3, %6
  %7 = phi i8 [ %14, %6 ], [ %4, %3 ]
  %8 = phi i64 [ %13, %6 ], [ 1469598103934665603, %3 ]
  %9 = phi ptr [ %10, %6 ], [ %1, %3 ]
  %10 = getelementptr inbounds i8, ptr %9, i64 1
  %11 = zext i8 %7 to i64
  %12 = xor i64 %8, %11
  %13 = mul i64 %12, 1099511628211
  %14 = load i8, ptr %10, align 1
  %15 = icmp eq i8 %14, 0
  br i1 %15, label %16, label %6

16:                                               ; preds = %6, %3
  %17 = phi i64 [ 1469598103934665603, %3 ], [ %13, %6 ]
  %18 = load i64, ptr %0, align 8
  %19 = add nsw i64 %18, -1
  %20 = and i64 %19, %17
  %21 = getelementptr inbounds %struct.HDict, ptr %0, i64 0, i32 3
  %22 = load ptr, ptr %21, align 8
  %23 = getelementptr inbounds %struct.HDict, ptr %0, i64 0, i32 5
  br label %24

24:                                               ; preds = %46, %16
  %25 = phi i64 [ %20, %16 ], [ %49, %46 ]
  %26 = phi i64 [ -1, %16 ], [ %47, %46 ]
  %27 = getelementptr inbounds ptr, ptr %22, i64 %25
  %28 = load ptr, ptr %27, align 8
  %29 = ptrtoint ptr %28 to i64
  switch i64 %29, label %38 [
    i64 0, label %30
    i64 1, label %35
  ]

30:                                               ; preds = %24
  %31 = icmp slt i64 %26, 0
  %32 = select i1 %31, i64 %25, i64 %26
  %33 = getelementptr inbounds ptr, ptr %22, i64 %32
  %34 = load ptr, ptr %33, align 8
  br label %50

35:                                               ; preds = %24
  %36 = icmp slt i64 %26, 0
  %37 = select i1 %36, i64 %25, i64 %26
  br label %46

38:                                               ; preds = %24
  %39 = load ptr, ptr %23, align 8
  %40 = getelementptr inbounds i64, ptr %39, i64 %25
  %41 = load i64, ptr %40, align 8
  %42 = icmp eq i64 %41, %17
  br i1 %42, label %43, label %46

43:                                               ; preds = %38
  %44 = tail call i32 @strcmp(ptr noundef nonnull dereferenceable(1) %28, ptr noundef nonnull dereferenceable(1) %1) #1025
  %45 = icmp eq i32 %44, 0
  br i1 %45, label %50, label %46

46:                                               ; preds = %43, %38, %35
  %47 = phi i64 [ %26, %43 ], [ %26, %38 ], [ %37, %35 ]
  %48 = add nsw i64 %25, 1
  %49 = and i64 %48, %19
  br label %24

50:                                               ; preds = %43, %30
  %51 = phi ptr [ %34, %30 ], [ %28, %43 ]
  %52 = phi i64 [ %32, %30 ], [ %25, %43 ]
  %53 = icmp ult ptr %51, inttoptr (i64 2 to ptr)
  br i1 %53, label %67, label %54

54:                                               ; preds = %50
  %55 = tail call i64 @strlen(ptr noundef nonnull dereferenceable(1) %2) #1025
  %56 = add i64 %55, 1
  %57 = tail call noalias ptr @malloc(i64 noundef %56) #1023
  %58 = icmp eq ptr %57, null
  br i1 %58, label %60, label %59

59:                                               ; preds = %54
  tail call void @llvm.memcpy.p0.p0.i64(ptr nonnull align 1 %57, ptr align 1 %2, i64 %56, i1 false)
  br label %60

60:                                               ; preds = %54, %59
  %61 = getelementptr inbounds %struct.HDict, ptr %0, i64 0, i32 4
  %62 = load ptr, ptr %61, align 8
  %63 = getelementptr inbounds ptr, ptr %62, i64 %52
  %64 = load ptr, ptr %63, align 8
  tail call void @free(ptr noundef %64) #1026
  %65 = load ptr, ptr %61, align 8
  %66 = getelementptr inbounds ptr, ptr %65, i64 %52
  store ptr %57, ptr %66, align 8
  br label %172

67:                                               ; preds = %50
  %68 = getelementptr inbounds %struct.HDict, ptr %0, i64 0, i32 1
  %69 = load i64, ptr %68, align 8
  %70 = getelementptr inbounds %struct.HDict, ptr %0, i64 0, i32 2
  %71 = load i64, ptr %70, align 8
  %72 = add nsw i64 %71, %69
  %73 = mul i64 %72, 10
  %74 = add i64 %73, 10
  %75 = mul nsw i64 %18, 7
  %76 = icmp sgt i64 %74, %75
  br i1 %76, label %77, label %145

77:                                               ; preds = %67
  %78 = mul i64 %69, 10
  %79 = add i64 %78, 10
  %80 = mul nsw i64 %18, 6
  %81 = icmp sgt i64 %79, %80
  %82 = zext i1 %81 to i64
  %83 = shl nsw i64 %18, %82
  %84 = tail call noalias ptr @calloc(i64 noundef %83, i64 noundef 8) #1024
  %85 = tail call noalias ptr @calloc(i64 noundef %83, i64 noundef 8) #1024
  %86 = tail call noalias ptr @calloc(i64 noundef %83, i64 noundef 8) #1024
  %87 = add nsw i64 %83, -1
  %88 = icmp sgt i64 %18, 0
  br i1 %88, label %89, label %117

89:                                               ; preds = %77
  %90 = getelementptr inbounds %struct.HDict, ptr %0, i64 0, i32 4
  br label %91

91:                                               ; preds = %114, %89
  %92 = phi i64 [ 0, %89 ], [ %115, %114 ]
  %93 = getelementptr inbounds ptr, ptr %22, i64 %92
  %94 = load ptr, ptr %93, align 8
  %95 = icmp ult ptr %94, inttoptr (i64 2 to ptr)
  br i1 %95, label %114, label %96

96:                                               ; preds = %91
  %97 = load ptr, ptr %23, align 8
  %98 = getelementptr inbounds i64, ptr %97, i64 %92
  %99 = load i64, ptr %98, align 8
  br label %100

100:                                              ; preds = %100, %96
  %101 = phi i64 [ %99, %96 ], [ %106, %100 ]
  %102 = and i64 %101, %87
  %103 = getelementptr inbounds ptr, ptr %84, i64 %102
  %104 = load ptr, ptr %103, align 8
  %105 = icmp eq ptr %104, null
  %106 = add nsw i64 %102, 1
  br i1 %105, label %107, label %100

107:                                              ; preds = %100
  %108 = getelementptr inbounds ptr, ptr %84, i64 %102
  store ptr %94, ptr %108, align 8
  %109 = load ptr, ptr %90, align 8
  %110 = getelementptr inbounds ptr, ptr %109, i64 %92
  %111 = load ptr, ptr %110, align 8
  %112 = getelementptr inbounds ptr, ptr %85, i64 %102
  store ptr %111, ptr %112, align 8
  %113 = getelementptr inbounds i64, ptr %86, i64 %102
  store i64 %99, ptr %113, align 8
  br label %114

114:                                              ; preds = %107, %91
  %115 = add nuw nsw i64 %92, 1
  %116 = icmp eq i64 %115, %18
  br i1 %116, label %117, label %91

117:                                              ; preds = %114, %77
  tail call void @free(ptr noundef %22) #1026
  %118 = getelementptr inbounds %struct.HDict, ptr %0, i64 0, i32 4
  %119 = load ptr, ptr %118, align 8
  tail call void @free(ptr noundef %119) #1026
  %120 = load ptr, ptr %23, align 8
  tail call void @free(ptr noundef %120) #1026
  store ptr %84, ptr %21, align 8
  store ptr %85, ptr %118, align 8
  store ptr %86, ptr %23, align 8
  store i64 %83, ptr %0, align 8
  store i64 0, ptr %70, align 8
  %121 = and i64 %87, %17
  br label %122

122:                                              ; preds = %141, %117
  %123 = phi i64 [ %121, %117 ], [ %144, %141 ]
  %124 = phi i64 [ -1, %117 ], [ %142, %141 ]
  %125 = getelementptr inbounds ptr, ptr %84, i64 %123
  %126 = load ptr, ptr %125, align 8
  %127 = ptrtoint ptr %126 to i64
  switch i64 %127, label %134 [
    i64 0, label %128
    i64 1, label %131
  ]

128:                                              ; preds = %122
  %129 = icmp slt i64 %124, 0
  %130 = select i1 %129, i64 %123, i64 %124
  br label %149

131:                                              ; preds = %122
  %132 = icmp slt i64 %124, 0
  %133 = select i1 %132, i64 %123, i64 %124
  br label %141

134:                                              ; preds = %122
  %135 = getelementptr inbounds i64, ptr %86, i64 %123
  %136 = load i64, ptr %135, align 8
  %137 = icmp eq i64 %136, %17
  br i1 %137, label %138, label %141

138:                                              ; preds = %134
  %139 = tail call i32 @strcmp(ptr noundef nonnull dereferenceable(1) %126, ptr noundef nonnull dereferenceable(1) %1) #1025
  %140 = icmp eq i32 %139, 0
  br i1 %140, label %149, label %141

141:                                              ; preds = %138, %134, %131
  %142 = phi i64 [ %124, %138 ], [ %124, %134 ], [ %133, %131 ]
  %143 = add nsw i64 %123, 1
  %144 = and i64 %143, %87
  br label %122

145:                                              ; preds = %67
  %146 = icmp eq ptr %51, inttoptr (i64 1 to ptr)
  br i1 %146, label %147, label %149

147:                                              ; preds = %145
  %148 = add nsw i64 %71, -1
  store i64 %148, ptr %70, align 8
  br label %149

149:                                              ; preds = %138, %128, %145, %147
  %150 = phi ptr [ %22, %147 ], [ %22, %145 ], [ %84, %128 ], [ %84, %138 ]
  %151 = phi i64 [ %52, %147 ], [ %52, %145 ], [ %130, %128 ], [ %123, %138 ]
  %152 = tail call i64 @strlen(ptr noundef nonnull dereferenceable(1) %1) #1025
  %153 = add i64 %152, 1
  %154 = tail call noalias ptr @malloc(i64 noundef %153) #1023
  %155 = icmp eq ptr %154, null
  br i1 %155, label %157, label %156

156:                                              ; preds = %149
  tail call void @llvm.memcpy.p0.p0.i64(ptr nonnull align 1 %154, ptr nonnull align 1 %1, i64 %153, i1 false)
  br label %157

157:                                              ; preds = %149, %156
  %158 = getelementptr inbounds ptr, ptr %150, i64 %151
  store ptr %154, ptr %158, align 8
  %159 = tail call i64 @strlen(ptr noundef nonnull dereferenceable(1) %2) #1025
  %160 = add i64 %159, 1
  %161 = tail call noalias ptr @malloc(i64 noundef %160) #1023
  %162 = icmp eq ptr %161, null
  br i1 %162, label %164, label %163

163:                                              ; preds = %157
  tail call void @llvm.memcpy.p0.p0.i64(ptr nonnull align 1 %161, ptr align 1 %2, i64 %160, i1 false)
  br label %164

164:                                              ; preds = %157, %163
  %165 = getelementptr inbounds %struct.HDict, ptr %0, i64 0, i32 4
  %166 = load ptr, ptr %165, align 8
  %167 = getelementptr inbounds ptr, ptr %166, i64 %151
  store ptr %161, ptr %167, align 8
  %168 = load ptr, ptr %23, align 8
  %169 = getelementptr inbounds i64, ptr %168, i64 %151
  store i64 %17, ptr %169, align 8
  %170 = load i64, ptr %68, align 8
  %171 = add nsw i64 %170, 1
  store i64 %171, ptr %68, align 8
  br label %172

172:                                              ; preds = %164, %60
  ret ptr %0
}


define dso_local noundef ptr @hi_dict_del(ptr noundef returned %0, ptr nocapture noundef readonly %1) local_unnamed_addr #1006 {
  %3 = load i8, ptr %1, align 1
  %4 = icmp eq i8 %3, 0
  br i1 %4, label %15, label %5

5:                                                ; preds = %2, %5
  %6 = phi i8 [ %13, %5 ], [ %3, %2 ]
  %7 = phi i64 [ %12, %5 ], [ 1469598103934665603, %2 ]
  %8 = phi ptr [ %9, %5 ], [ %1, %2 ]
  %9 = getelementptr inbounds i8, ptr %8, i64 1
  %10 = zext i8 %6 to i64
  %11 = xor i64 %7, %10
  %12 = mul i64 %11, 1099511628211
  %13 = load i8, ptr %9, align 1
  %14 = icmp eq i8 %13, 0
  br i1 %14, label %15, label %5

15:                                               ; preds = %5, %2
  %16 = phi i64 [ 1469598103934665603, %2 ], [ %12, %5 ]
  %17 = load i64, ptr %0, align 8
  %18 = add nsw i64 %17, -1
  %19 = and i64 %18, %16
  %20 = getelementptr inbounds %struct.HDict, ptr %0, i64 0, i32 3
  %21 = load ptr, ptr %20, align 8
  %22 = getelementptr inbounds %struct.HDict, ptr %0, i64 0, i32 5
  br label %23

23:                                               ; preds = %45, %15
  %24 = phi i64 [ %19, %15 ], [ %48, %45 ]
  %25 = phi i64 [ -1, %15 ], [ %46, %45 ]
  %26 = getelementptr inbounds ptr, ptr %21, i64 %24
  %27 = load ptr, ptr %26, align 8
  %28 = ptrtoint ptr %27 to i64
  switch i64 %28, label %37 [
    i64 0, label %29
    i64 1, label %34
  ]

29:                                               ; preds = %23
  %30 = icmp slt i64 %25, 0
  %31 = select i1 %30, i64 %24, i64 %25
  %32 = getelementptr inbounds ptr, ptr %21, i64 %31
  %33 = load ptr, ptr %32, align 8
  br label %49

34:                                               ; preds = %23
  %35 = icmp slt i64 %25, 0
  %36 = select i1 %35, i64 %24, i64 %25
  br label %45

37:                                               ; preds = %23
  %38 = load ptr, ptr %22, align 8
  %39 = getelementptr inbounds i64, ptr %38, i64 %24
  %40 = load i64, ptr %39, align 8
  %41 = icmp eq i64 %40, %16
  br i1 %41, label %42, label %45

42:                                               ; preds = %37
  %43 = tail call i32 @strcmp(ptr noundef nonnull dereferenceable(1) %27, ptr noundef nonnull dereferenceable(1) %1) #1025
  %44 = icmp eq i32 %43, 0
  br i1 %44, label %49, label %45

45:                                               ; preds = %42, %37, %34
  %46 = phi i64 [ %25, %42 ], [ %25, %37 ], [ %36, %34 ]
  %47 = add nsw i64 %24, 1
  %48 = and i64 %47, %18
  br label %23

49:                                               ; preds = %42, %29
  %50 = phi ptr [ %33, %29 ], [ %27, %42 ]
  %51 = phi i64 [ %31, %29 ], [ %24, %42 ]
  %52 = icmp ult ptr %50, inttoptr (i64 2 to ptr)
  br i1 %52, label %67, label %53

53:                                               ; preds = %49
  tail call void @free(ptr noundef %50) #1026
  %54 = getelementptr inbounds %struct.HDict, ptr %0, i64 0, i32 4
  %55 = load ptr, ptr %54, align 8
  %56 = getelementptr inbounds ptr, ptr %55, i64 %51
  %57 = load ptr, ptr %56, align 8
  tail call void @free(ptr noundef %57) #1026
  %58 = load ptr, ptr %20, align 8
  %59 = getelementptr inbounds ptr, ptr %58, i64 %51
  store ptr inttoptr (i64 1 to ptr), ptr %59, align 8
  %60 = load ptr, ptr %54, align 8
  %61 = getelementptr inbounds ptr, ptr %60, i64 %51
  store ptr null, ptr %61, align 8
  %62 = load ptr, ptr %22, align 8
  %63 = getelementptr inbounds i64, ptr %62, i64 %51
  store i64 0, ptr %63, align 8
  %64 = getelementptr inbounds %struct.HDict, ptr %0, i64 0, i32 1
  %65 = load <2 x i64>, ptr %64, align 8
  %66 = add nsw <2 x i64> %65, <i64 -1, i64 1>
  store <2 x i64> %66, ptr %64, align 8
  br label %67

67:                                               ; preds = %49, %53
  ret ptr %0
}

define dso_local noundef i64 @hi_dict_free(ptr nocapture noundef %0) local_unnamed_addr #1006 {
  %2 = load i64, ptr %0, align 8
  %3 = icmp sgt i64 %2, 0
  br i1 %3, label %4, label %7

4:                                                ; preds = %1
  %5 = getelementptr inbounds %struct.HDict, ptr %0, i64 0, i32 3
  %6 = getelementptr inbounds %struct.HDict, ptr %0, i64 0, i32 4
  br label %14

7:                                                ; preds = %26, %1
  %8 = getelementptr inbounds %struct.HDict, ptr %0, i64 0, i32 3
  %9 = load ptr, ptr %8, align 8
  tail call void @free(ptr noundef %9) #1026
  %10 = getelementptr inbounds %struct.HDict, ptr %0, i64 0, i32 4
  %11 = load ptr, ptr %10, align 8
  tail call void @free(ptr noundef %11) #1026
  %12 = getelementptr inbounds %struct.HDict, ptr %0, i64 0, i32 5
  %13 = load ptr, ptr %12, align 8
  tail call void @free(ptr noundef %13) #1026
  tail call void @free(ptr noundef nonnull %0) #1026
  ret i64 0

14:                                               ; preds = %4, %26
  %15 = phi i64 [ %2, %4 ], [ %27, %26 ]
  %16 = phi i64 [ 0, %4 ], [ %28, %26 ]
  %17 = load ptr, ptr %5, align 8
  %18 = getelementptr inbounds ptr, ptr %17, i64 %16
  %19 = load ptr, ptr %18, align 8
  %20 = icmp ult ptr %19, inttoptr (i64 2 to ptr)
  br i1 %20, label %26, label %21

21:                                               ; preds = %14
  tail call void @free(ptr noundef %19) #1026
  %22 = load ptr, ptr %6, align 8
  %23 = getelementptr inbounds ptr, ptr %22, i64 %16
  %24 = load ptr, ptr %23, align 8
  tail call void @free(ptr noundef %24) #1026
  %25 = load i64, ptr %0, align 8
  br label %26

26:                                               ; preds = %14, %21
  %27 = phi i64 [ %15, %14 ], [ %25, %21 ]
  %28 = add nuw nsw i64 %16, 1
  %29 = icmp slt i64 %28, %27
  br i1 %29, label %14, label %7
}

define dso_local noalias noundef ptr @hi_dict_keys_join(ptr nocapture noundef readonly %0, i64 noundef %1) local_unnamed_addr #1008 {
  %3 = load i64, ptr %0, align 8
  %4 = icmp sgt i64 %3, 0
  br i1 %4, label %5, label %10

5:                                                ; preds = %2
  %6 = getelementptr inbounds %struct.HDict, ptr %0, i64 0, i32 3
  %7 = load ptr, ptr %6, align 8
  br label %24

8:                                                ; preds = %35
  %9 = add i64 %37, 1
  br label %10

10:                                               ; preds = %8, %2
  %11 = phi i64 [ 0, %2 ], [ %36, %8 ]
  %12 = phi i64 [ 2, %2 ], [ %9, %8 ]
  %13 = icmp sgt i64 %1, -1
  %14 = icmp sgt i64 %11, 0
  %15 = select i1 %13, i1 %14, i1 false
  %16 = add nsw i64 %11, -1
  %17 = select i1 %15, i64 %16, i64 0
  %18 = add i64 %12, %17
  %19 = tail call noalias ptr @malloc(i64 noundef %18) #1023
  br i1 %4, label %20, label %40

20:                                               ; preds = %10
  %21 = getelementptr inbounds %struct.HDict, ptr %0, i64 0, i32 3
  %22 = load ptr, ptr %21, align 8
  %23 = trunc i64 %1 to i8
  br label %43

24:                                               ; preds = %5, %35
  %25 = phi i64 [ 1, %5 ], [ %37, %35 ]
  %26 = phi i64 [ 0, %5 ], [ %36, %35 ]
  %27 = phi i64 [ 0, %5 ], [ %38, %35 ]
  %28 = getelementptr inbounds ptr, ptr %7, i64 %27
  %29 = load ptr, ptr %28, align 8
  %30 = icmp ult ptr %29, inttoptr (i64 2 to ptr)
  br i1 %30, label %35, label %31

31:                                               ; preds = %24
  %32 = tail call i64 @strlen(ptr noundef nonnull dereferenceable(1) %29) #1025
  %33 = add i64 %32, %25
  %34 = add nsw i64 %26, 1
  br label %35

35:                                               ; preds = %24, %31
  %36 = phi i64 [ %34, %31 ], [ %26, %24 ]
  %37 = phi i64 [ %33, %31 ], [ %25, %24 ]
  %38 = add nuw nsw i64 %27, 1
  %39 = icmp eq i64 %38, %3
  br i1 %39, label %8, label %24

40:                                               ; preds = %61, %10
  %41 = phi i64 [ 0, %10 ], [ %62, %61 ]
  %42 = getelementptr inbounds i8, ptr %19, i64 %41
  store i8 0, ptr %42, align 1
  ret ptr %19

43:                                               ; preds = %20, %61
  %44 = phi i64 [ 0, %20 ], [ %64, %61 ]
  %45 = phi i64 [ 1, %20 ], [ %63, %61 ]
  %46 = phi i64 [ 0, %20 ], [ %62, %61 ]
  %47 = getelementptr inbounds ptr, ptr %22, i64 %44
  %48 = load ptr, ptr %47, align 8
  %49 = icmp ult ptr %48, inttoptr (i64 2 to ptr)
  br i1 %49, label %61, label %50

50:                                               ; preds = %43
  %51 = icmp eq i64 %45, 0
  %52 = and i1 %13, %51
  br i1 %52, label %53, label %56

53:                                               ; preds = %50
  %54 = add i64 %46, 1
  %55 = getelementptr inbounds i8, ptr %19, i64 %46
  store i8 %23, ptr %55, align 1
  br label %56

56:                                               ; preds = %53, %50
  %57 = phi i64 [ %54, %53 ], [ %46, %50 ]
  %58 = tail call i64 @strlen(ptr noundef nonnull dereferenceable(1) %48) #1025
  %59 = getelementptr inbounds i8, ptr %19, i64 %57
  tail call void @llvm.memcpy.p0.p0.i64(ptr align 1 %59, ptr align 1 %48, i64 %58, i1 false)
  %60 = add i64 %58, %57
  br label %61

61:                                               ; preds = %43, %56
  %62 = phi i64 [ %60, %56 ], [ %46, %43 ]
  %63 = phi i64 [ 0, %56 ], [ %45, %43 ]
  %64 = add nuw nsw i64 %44, 1
  %65 = icmp eq i64 %64, %3
  br i1 %65, label %40, label %43
}



define dso_local noalias noundef ptr @hi_dict_to_json(ptr nocapture noundef readonly %0) local_unnamed_addr #1008 {
  %2 = load i64, ptr %0, align 8
  %3 = icmp sgt i64 %2, 0
  br i1 %3, label %6, label %4

4:                                                ; preds = %1
  %5 = tail call noalias dereferenceable_or_null(12) ptr @malloc(i64 noundef 12) #1023
  store i8 123, ptr %5, align 1
  br label %36

6:                                                ; preds = %1
  %7 = getelementptr inbounds %struct.HDict, ptr %0, i64 0, i32 3
  %8 = load ptr, ptr %7, align 8
  %9 = getelementptr inbounds %struct.HDict, ptr %0, i64 0, i32 4
  br label %17

10:                                               ; preds = %32
  %11 = add i64 %33, 8
  %12 = tail call noalias ptr @malloc(i64 noundef %11) #1023
  store i8 123, ptr %12, align 1
  br i1 %3, label %13, label %36

13:                                               ; preds = %10
  %14 = getelementptr inbounds %struct.HDict, ptr %0, i64 0, i32 3
  %15 = load ptr, ptr %14, align 8
  %16 = getelementptr inbounds %struct.HDict, ptr %0, i64 0, i32 4
  br label %41

17:                                               ; preds = %6, %32
  %18 = phi i64 [ 4, %6 ], [ %33, %32 ]
  %19 = phi i64 [ 0, %6 ], [ %34, %32 ]
  %20 = getelementptr inbounds ptr, ptr %8, i64 %19
  %21 = load ptr, ptr %20, align 8
  %22 = icmp ult ptr %21, inttoptr (i64 2 to ptr)
  br i1 %22, label %32, label %23

23:                                               ; preds = %17
  %24 = tail call i64 @strlen(ptr noundef nonnull dereferenceable(1) %21) #1025
  %25 = load ptr, ptr %9, align 8
  %26 = getelementptr inbounds ptr, ptr %25, i64 %19
  %27 = load ptr, ptr %26, align 8
  %28 = tail call i64 @strlen(ptr noundef nonnull dereferenceable(1) %27) #1025
  %29 = add i64 %18, 4
  %30 = add i64 %29, %24
  %31 = add i64 %30, %28
  br label %32

32:                                               ; preds = %17, %23
  %33 = phi i64 [ %31, %23 ], [ %18, %17 ]
  %34 = add nuw nsw i64 %19, 1
  %35 = icmp eq i64 %34, %2
  br i1 %35, label %10, label %17

36:                                               ; preds = %69, %4, %10
  %37 = phi ptr [ %12, %10 ], [ %5, %4 ], [ %12, %69 ]
  %38 = phi i64 [ 1, %10 ], [ 1, %4 ], [ %70, %69 ]
  %39 = getelementptr inbounds i8, ptr %37, i64 %38
  store i8 125, ptr %39, align 1
  %40 = getelementptr i8, ptr %39, i64 1
  store i8 0, ptr %40, align 1
  ret ptr %37

41:                                               ; preds = %13, %69
  %42 = phi i64 [ 0, %13 ], [ %72, %69 ]
  %43 = phi i64 [ 1, %13 ], [ %71, %69 ]
  %44 = phi i64 [ 1, %13 ], [ %70, %69 ]
  %45 = getelementptr inbounds ptr, ptr %15, i64 %42
  %46 = load ptr, ptr %45, align 8
  %47 = icmp ult ptr %46, inttoptr (i64 2 to ptr)
  br i1 %47, label %69, label %48

48:                                               ; preds = %41
  %49 = icmp eq i64 %43, 0
  br i1 %49, label %50, label %53

50:                                               ; preds = %48
  %51 = add i64 %44, 1
  %52 = getelementptr inbounds i8, ptr %12, i64 %44
  store i8 44, ptr %52, align 1
  br label %53

53:                                               ; preds = %50, %48
  %54 = phi i64 [ %44, %48 ], [ %51, %50 ]
  %55 = add i64 %54, 1
  %56 = getelementptr inbounds i8, ptr %12, i64 %54
  store i8 34, ptr %56, align 1
  %57 = tail call i64 @strlen(ptr noundef nonnull dereferenceable(1) %46) #1025
  %58 = getelementptr inbounds i8, ptr %12, i64 %55
  tail call void @llvm.memcpy.p0.p0.i64(ptr nonnull align 1 %58, ptr align 1 %46, i64 %57, i1 false)
  %59 = add i64 %57, %55
  %60 = getelementptr inbounds i8, ptr %12, i64 %59
  store i8 34, ptr %60, align 1
  %61 = add i64 %59, 2
  %62 = getelementptr i8, ptr %60, i64 1
  store i8 58, ptr %62, align 1
  %63 = load ptr, ptr %16, align 8
  %64 = getelementptr inbounds ptr, ptr %63, i64 %42
  %65 = load ptr, ptr %64, align 8
  %66 = tail call i64 @strlen(ptr noundef nonnull dereferenceable(1) %65) #1025
  %67 = getelementptr inbounds i8, ptr %12, i64 %61
  tail call void @llvm.memcpy.p0.p0.i64(ptr nonnull align 1 %67, ptr align 1 %65, i64 %66, i1 false)
  %68 = add i64 %66, %61
  br label %69

69:                                               ; preds = %41, %53
  %70 = phi i64 [ %68, %53 ], [ %44, %41 ]
  %71 = phi i64 [ 0, %53 ], [ %43, %41 ]
  %72 = add nuw nsw i64 %42, 1
  %73 = icmp eq i64 %72, %2
  br i1 %73, label %36, label %41
}

define dso_local noalias noundef ptr @hi_sbuf_new(i64 noundef %0) local_unnamed_addr #1011 {
  %2 = tail call i64 @llvm.smax.i64(i64 %0, i64 16)
  %3 = tail call noalias dereferenceable_or_null(24) ptr @malloc(i64 noundef 24) #1023
  store i64 %2, ptr %3, align 8
  %4 = getelementptr inbounds %struct.HSBuf, ptr %3, i64 0, i32 1
  store i64 0, ptr %4, align 8
  %5 = add nuw i64 %2, 1
  %6 = tail call noalias ptr @malloc(i64 noundef %5) #1023
  %7 = getelementptr inbounds %struct.HSBuf, ptr %3, i64 0, i32 2
  store ptr %6, ptr %7, align 8
  store i8 0, ptr %6, align 1
  ret ptr %3
}

define dso_local i64 @hi_sbuf_len(ptr nocapture noundef readonly %0) local_unnamed_addr #1004 {
  %2 = getelementptr inbounds %struct.HSBuf, ptr %0, i64 0, i32 1
  %3 = load i64, ptr %2, align 8
  ret i64 %3
}

define dso_local i64 @hi_sbuf_cap(ptr nocapture noundef readonly %0) local_unnamed_addr #1004 {
  %2 = load i64, ptr %0, align 8
  ret i64 %2
}

define dso_local ptr @hi_sbuf_str(ptr nocapture noundef readonly %0) local_unnamed_addr #1004 {
  %2 = getelementptr inbounds %struct.HSBuf, ptr %0, i64 0, i32 2
  %3 = load ptr, ptr %2, align 8
  ret ptr %3
}

define dso_local noundef ptr @hi_sbuf_append(ptr noundef returned %0, ptr nocapture noundef readonly %1) local_unnamed_addr #1006 {
  %3 = tail call i64 @strlen(ptr noundef nonnull dereferenceable(1) %1) #1025
  %4 = getelementptr inbounds %struct.HSBuf, ptr %0, i64 0, i32 1
  %5 = load i64, ptr %4, align 8
  %6 = add nsw i64 %5, %3
  %7 = load i64, ptr %0, align 8
  %8 = icmp sgt i64 %6, %7
  br i1 %8, label %9, label %23

9:                                                ; preds = %2
  %10 = shl nsw i64 %7, 1
  %11 = tail call i64 @llvm.smax.i64(i64 %10, i64 16)
  br label %12

12:                                               ; preds = %12, %9
  %13 = phi i64 [ %11, %9 ], [ %15, %12 ]
  %14 = icmp slt i64 %13, %6
  %15 = shl nsw i64 %13, 1
  br i1 %14, label %12, label %16

16:                                               ; preds = %12
  %17 = getelementptr inbounds %struct.HSBuf, ptr %0, i64 0, i32 2
  %18 = load ptr, ptr %17, align 8
  %19 = or disjoint i64 %13, 1
  %20 = tail call ptr @realloc(ptr noundef %18, i64 noundef %19) #1027
  %21 = icmp eq ptr %20, null
  br i1 %21, label %23, label %22

22:                                               ; preds = %16
  store ptr %20, ptr %17, align 8
  store i64 %13, ptr %0, align 8
  br label %23

23:                                               ; preds = %2, %16, %22
  %24 = getelementptr inbounds %struct.HSBuf, ptr %0, i64 0, i32 2
  %25 = load ptr, ptr %24, align 8
  %26 = load i64, ptr %4, align 8
  %27 = getelementptr inbounds i8, ptr %25, i64 %26
  %28 = add i64 %3, 1
  tail call void @llvm.memcpy.p0.p0.i64(ptr align 1 %27, ptr align 1 %1, i64 %28, i1 false)
  %29 = load i64, ptr %4, align 8
  %30 = add nsw i64 %29, %3
  store i64 %30, ptr %4, align 8
  ret ptr %0
}

define dso_local noundef ptr @hi_sbuf_push(ptr noundef returned %0, i64 noundef %1) local_unnamed_addr #1006 {
  %3 = getelementptr inbounds %struct.HSBuf, ptr %0, i64 0, i32 1
  %4 = load i64, ptr %3, align 8
  %5 = load i64, ptr %0, align 8
  %6 = icmp slt i64 %4, %5
  br i1 %6, label %21, label %7

7:                                                ; preds = %2
  %8 = shl nsw i64 %5, 1
  %9 = tail call i64 @llvm.smax.i64(i64 %8, i64 16)
  br label %10

10:                                               ; preds = %10, %7
  %11 = phi i64 [ %9, %7 ], [ %13, %10 ]
  %12 = icmp sgt i64 %11, %4
  %13 = shl nsw i64 %11, 1
  br i1 %12, label %14, label %10

14:                                               ; preds = %10
  %15 = getelementptr inbounds %struct.HSBuf, ptr %0, i64 0, i32 2
  %16 = load ptr, ptr %15, align 8
  %17 = or disjoint i64 %11, 1
  %18 = tail call ptr @realloc(ptr noundef %16, i64 noundef %17) #1027
  %19 = icmp eq ptr %18, null
  br i1 %19, label %21, label %20

20:                                               ; preds = %14
  store ptr %18, ptr %15, align 8
  store i64 %11, ptr %0, align 8
  br label %21

21:                                               ; preds = %2, %14, %20
  %22 = trunc i64 %1 to i8
  %23 = getelementptr inbounds %struct.HSBuf, ptr %0, i64 0, i32 2
  %24 = load ptr, ptr %23, align 8
  %25 = load i64, ptr %3, align 8
  %26 = getelementptr inbounds i8, ptr %24, i64 %25
  store i8 %22, ptr %26, align 1
  %27 = load i64, ptr %3, align 8
  %28 = add nsw i64 %27, 1
  store i64 %28, ptr %3, align 8
  %29 = load ptr, ptr %23, align 8
  %30 = getelementptr inbounds i8, ptr %29, i64 %28
  store i8 0, ptr %30, align 1
  ret ptr %0
}

define dso_local noundef ptr @hi_sbuf_append_int(ptr noundef returned %0, i64 noundef %1) local_unnamed_addr #1006 {
  %3 = alloca [24 x i8], align 16
  call void @llvm.lifetime.start.p0(i64 24, ptr nonnull %3) #1026
  %4 = icmp slt i64 %1, 0
  br i1 %4, label %5, label %34

5:                                                ; preds = %2
  %6 = getelementptr inbounds %struct.HSBuf, ptr %0, i64 0, i32 1
  %7 = load i64, ptr %6, align 8
  %8 = load i64, ptr %0, align 8
  %9 = icmp slt i64 %7, %8
  br i1 %9, label %24, label %10

10:                                               ; preds = %5
  %11 = shl nsw i64 %8, 1
  %12 = tail call i64 @llvm.smax.i64(i64 %11, i64 16)
  br label %13

13:                                               ; preds = %13, %10
  %14 = phi i64 [ %12, %10 ], [ %16, %13 ]
  %15 = icmp sgt i64 %14, %7
  %16 = shl nsw i64 %14, 1
  br i1 %15, label %17, label %13

17:                                               ; preds = %13
  %18 = getelementptr inbounds %struct.HSBuf, ptr %0, i64 0, i32 2
  %19 = load ptr, ptr %18, align 8
  %20 = or disjoint i64 %14, 1
  %21 = tail call ptr @realloc(ptr noundef %19, i64 noundef %20) #1027
  %22 = icmp eq ptr %21, null
  br i1 %22, label %24, label %23

23:                                               ; preds = %17
  store ptr %21, ptr %18, align 8
  store i64 %14, ptr %0, align 8
  br label %24

24:                                               ; preds = %5, %17, %23
  %25 = getelementptr inbounds %struct.HSBuf, ptr %0, i64 0, i32 2
  %26 = load ptr, ptr %25, align 8
  %27 = load i64, ptr %6, align 8
  %28 = getelementptr inbounds i8, ptr %26, i64 %27
  store i8 45, ptr %28, align 1
  %29 = load i64, ptr %6, align 8
  %30 = add nsw i64 %29, 1
  store i64 %30, ptr %6, align 8
  %31 = load ptr, ptr %25, align 8
  %32 = getelementptr inbounds i8, ptr %31, i64 %30
  store i8 0, ptr %32, align 1
  %33 = sub i64 0, %1
  br label %34

34:                                               ; preds = %2, %24
  %35 = phi i64 [ %33, %24 ], [ %1, %2 ]
  %36 = icmp eq i64 %35, 0
  br i1 %36, label %37, label %38

37:                                               ; preds = %34
  store i8 48, ptr %3, align 16
  br label %50

38:                                               ; preds = %34, %38
  %39 = phi i64 [ %44, %38 ], [ 0, %34 ]
  %40 = phi i64 [ %46, %38 ], [ %35, %34 ]
  %41 = urem i64 %40, 10
  %42 = trunc i64 %41 to i8
  %43 = or disjoint i8 %42, 48
  %44 = add nuw nsw i64 %39, 1
  %45 = getelementptr inbounds [24 x i8], ptr %3, i64 0, i64 %39
  store i8 %43, ptr %45, align 1
  %46 = udiv i64 %40, 10
  %47 = icmp ugt i64 %40, 9
  %48 = icmp ult i64 %39, 23
  %49 = and i1 %47, %48
  br i1 %49, label %38, label %50

50:                                               ; preds = %38, %37
  %51 = phi i64 [ 1, %37 ], [ %44, %38 ]
  %52 = getelementptr inbounds %struct.HSBuf, ptr %0, i64 0, i32 1
  %53 = getelementptr inbounds %struct.HSBuf, ptr %0, i64 0, i32 2
  %54 = load i64, ptr %52, align 8
  br label %55

55:                                               ; preds = %50, %74
  %56 = phi i64 [ %54, %50 ], [ %81, %74 ]
  %57 = phi i64 [ %51, %50 ], [ %58, %74 ]
  %58 = add nsw i64 %57, -1
  %59 = load i64, ptr %0, align 8
  %60 = icmp slt i64 %56, %59
  br i1 %60, label %74, label %61

61:                                               ; preds = %55
  %62 = shl nsw i64 %59, 1
  %63 = tail call i64 @llvm.smax.i64(i64 %62, i64 16)
  br label %64

64:                                               ; preds = %64, %61
  %65 = phi i64 [ %63, %61 ], [ %67, %64 ]
  %66 = icmp sgt i64 %65, %56
  %67 = shl nsw i64 %65, 1
  br i1 %66, label %68, label %64

68:                                               ; preds = %64
  %69 = load ptr, ptr %53, align 8
  %70 = or disjoint i64 %65, 1
  %71 = tail call ptr @realloc(ptr noundef %69, i64 noundef %70) #1027
  %72 = icmp eq ptr %71, null
  br i1 %72, label %74, label %73

73:                                               ; preds = %68
  store ptr %71, ptr %53, align 8
  store i64 %65, ptr %0, align 8
  br label %74

74:                                               ; preds = %55, %68, %73
  %75 = getelementptr inbounds [24 x i8], ptr %3, i64 0, i64 %58
  %76 = load i8, ptr %75, align 1
  %77 = load ptr, ptr %53, align 8
  %78 = load i64, ptr %52, align 8
  %79 = getelementptr inbounds i8, ptr %77, i64 %78
  store i8 %76, ptr %79, align 1
  %80 = load i64, ptr %52, align 8
  %81 = add nsw i64 %80, 1
  store i64 %81, ptr %52, align 8
  %82 = icmp sgt i64 %57, 1
  br i1 %82, label %55, label %83

83:                                               ; preds = %74
  %84 = load ptr, ptr %53, align 8
  %85 = getelementptr inbounds i8, ptr %84, i64 %81
  store i8 0, ptr %85, align 1
  call void @llvm.lifetime.end.p0(i64 24, ptr nonnull %3) #1026
  ret ptr %0
}

define dso_local noundef ptr @hi_sbuf_clear(ptr noundef returned %0) local_unnamed_addr #1012 {
  %2 = getelementptr inbounds %struct.HSBuf, ptr %0, i64 0, i32 1
  store i64 0, ptr %2, align 8
  %3 = getelementptr inbounds %struct.HSBuf, ptr %0, i64 0, i32 2
  %4 = load ptr, ptr %3, align 8
  store i8 0, ptr %4, align 1
  ret ptr %0
}

define dso_local noundef i64 @hi_sbuf_free(ptr nocapture noundef %0) local_unnamed_addr #1013 {
  %2 = getelementptr inbounds %struct.HSBuf, ptr %0, i64 0, i32 2
  %3 = load ptr, ptr %2, align 8
  tail call void @free(ptr noundef %3) #1026
  tail call void @free(ptr noundef %0) #1026
  ret i64 0
}

define dso_local noalias noundef ptr @hi_clo_new(ptr noundef %0, ptr noundef %1) local_unnamed_addr #1011 {
  %3 = tail call noalias dereferenceable_or_null(16) ptr @malloc(i64 noundef 16) #1023
  %4 = icmp eq ptr %3, null
  br i1 %4, label %7, label %5

5:                                                ; preds = %2
  store ptr %0, ptr %3, align 8
  %6 = getelementptr inbounds %struct.HiClosure, ptr %3, i64 0, i32 1
  store ptr %1, ptr %6, align 8
  br label %7

7:                                                ; preds = %2, %5
  ret ptr %3
}

define dso_local noalias noundef ptr @hi_env_new(i64 noundef %0) local_unnamed_addr #1014 {
  %2 = icmp slt i64 %0, 1
  br i1 %2, label %5, label %3

3:                                                ; preds = %1
  %4 = tail call noalias ptr @calloc(i64 noundef %0, i64 noundef 8) #1024
  br label %5

5:                                                ; preds = %1, %3
  %6 = phi ptr [ %4, %3 ], [ null, %1 ]
  ret ptr %6
}

define dso_local noundef i64 @hi_env_set(ptr noundef writeonly %0, i64 noundef %1, i64 noundef %2) local_unnamed_addr #1015 {
  %4 = icmp ne ptr %0, null
  %5 = icmp sgt i64 %1, -1
  %6 = and i1 %4, %5
  br i1 %6, label %7, label %9

7:                                                ; preds = %3
  %8 = getelementptr inbounds i64, ptr %0, i64 %1
  store i64 %2, ptr %8, align 8
  br label %9

9:                                                ; preds = %7, %3
  ret i64 0
}

define dso_local i64 @hi_env_get(ptr noundef readonly %0, i64 noundef %1) local_unnamed_addr #1004 {
  %3 = icmp eq ptr %0, null
  %4 = icmp slt i64 %1, 0
  %5 = or i1 %3, %4
  br i1 %5, label %9, label %6

6:                                                ; preds = %2
  %7 = getelementptr inbounds i64, ptr %0, i64 %1
  %8 = load i64, ptr %7, align 8
  br label %9

9:                                                ; preds = %2, %6
  %10 = phi i64 [ %8, %6 ], [ 0, %2 ]
  ret i64 %10
}

define dso_local noundef i64 @hi_clo_make(i64 noundef %0, i64 noundef %1) local_unnamed_addr #1011 {
  %3 = tail call noalias dereferenceable_or_null(16) ptr @malloc(i64 noundef 16) #1023
  %4 = icmp eq ptr %3, null
  br i1 %4, label %10, label %5

5:                                                ; preds = %2
  %6 = inttoptr i64 %0 to ptr
  store ptr %6, ptr %3, align 8
  %7 = inttoptr i64 %1 to ptr
  %8 = getelementptr inbounds %struct.HiClosure, ptr %3, i64 0, i32 1
  store ptr %7, ptr %8, align 8
  %9 = ptrtoint ptr %3 to i64
  br label %10

10:                                               ; preds = %2, %5
  %11 = phi i64 [ %9, %5 ], [ 0, %2 ]
  ret i64 %11
}

define dso_local i64 @hi_clo_id(i64 noundef %0) local_unnamed_addr #1016 {
  %2 = icmp eq i64 %0, 0
  br i1 %2, label %7, label %3

3:                                                ; preds = %1
  %4 = inttoptr i64 %0 to ptr
  %5 = load ptr, ptr %4, align 8
  %6 = ptrtoint ptr %5 to i64
  br label %7

7:                                                ; preds = %1, %3
  %8 = phi i64 [ %6, %3 ], [ 0, %1 ]
  ret i64 %8
}

define dso_local i64 @hi_clo_env(i64 noundef %0) local_unnamed_addr #1016 {
  %2 = icmp eq i64 %0, 0
  br i1 %2, label %8, label %3

3:                                                ; preds = %1
  %4 = inttoptr i64 %0 to ptr
  %5 = getelementptr inbounds %struct.HiClosure, ptr %4, i64 0, i32 1
  %6 = load ptr, ptr %5, align 8
  %7 = ptrtoint ptr %6 to i64
  br label %8

8:                                                ; preds = %1, %3
  %9 = phi i64 [ %7, %3 ], [ 0, %1 ]
  ret i64 %9
}

define dso_local noundef i64 @hi_clo_env_alloc(i64 noundef %0) local_unnamed_addr #1014 {
  %2 = icmp slt i64 %0, 1
  br i1 %2, label %6, label %3

3:                                                ; preds = %1
  %4 = tail call noalias ptr @calloc(i64 noundef %0, i64 noundef 8) #1024
  %5 = ptrtoint ptr %4 to i64
  br label %6

6:                                                ; preds = %1, %3
  %7 = phi i64 [ %5, %3 ], [ 0, %1 ]
  ret i64 %7
}

define dso_local noundef i64 @hi_clo_env_set(i64 noundef %0, i64 noundef %1, i64 noundef %2) local_unnamed_addr #1017 {
  %4 = icmp ne i64 %0, 0
  %5 = icmp sgt i64 %1, -1
  %6 = and i1 %4, %5
  br i1 %6, label %7, label %10

7:                                                ; preds = %3
  %8 = inttoptr i64 %0 to ptr
  %9 = getelementptr inbounds i64, ptr %8, i64 %1
  store i64 %2, ptr %9, align 8
  br label %10

10:                                               ; preds = %3, %7
  ret i64 0
}

define dso_local i64 @hi_clo_env_get(i64 noundef %0, i64 noundef %1) local_unnamed_addr #1016 {
  %3 = icmp eq i64 %0, 0
  %4 = icmp slt i64 %1, 0
  %5 = or i1 %3, %4
  br i1 %5, label %10, label %6

6:                                                ; preds = %2
  %7 = inttoptr i64 %0 to ptr
  %8 = getelementptr inbounds i64, ptr %7, i64 %1
  %9 = load i64, ptr %8, align 8
  br label %10

10:                                               ; preds = %2, %6
  %11 = phi i64 [ %9, %6 ], [ 0, %2 ]
  ret i64 %11
}

define dso_local noundef i64 @hi_clo_f2b(double noundef %0) local_unnamed_addr #1018 {
  %2 = bitcast double %0 to i64
  ret i64 %2
}

define dso_local noundef double @hi_clo_b2f(i64 noundef %0) local_unnamed_addr #1018 {
  %2 = bitcast i64 %0 to double
  ret double %2
}

define dso_local noundef i64 @hi_clo_p2i(ptr noundef %0) local_unnamed_addr #1018 {
  %2 = ptrtoint ptr %0 to i64
  ret i64 %2
}

define dso_local noundef ptr @hi_clo_i2p(i64 noundef %0) local_unnamed_addr #1018 {
  %2 = inttoptr i64 %0 to ptr
  ret ptr %2
}

define dso_local noundef i64 @hi_res_ok_int(i64 noundef %0) local_unnamed_addr #1011 {
  %2 = tail call noalias dereferenceable_or_null(56) ptr @calloc(i64 noundef 1, i64 noundef 56) #1024
  %3 = icmp eq ptr %2, null
  br i1 %3, label %6, label %4

4:                                                ; preds = %1
  store i64 1, ptr %2, align 8
  %5 = getelementptr inbounds %struct.HiResult, ptr %2, i64 0, i32 2
  store i64 %0, ptr %5, align 8
  br label %6

6:                                                ; preds = %4, %1
  %7 = ptrtoint ptr %2 to i64
  ret i64 %7
}

define dso_local noundef i64 @hi_res_ok_fb(i64 noundef %0) local_unnamed_addr #1011 {
  %2 = tail call noalias dereferenceable_or_null(56) ptr @calloc(i64 noundef 1, i64 noundef 56) #1024
  %3 = icmp eq ptr %2, null
  br i1 %3, label %7, label %4

4:                                                ; preds = %1
  store i64 1, ptr %2, align 8
  %5 = getelementptr inbounds %struct.HiResult, ptr %2, i64 0, i32 1
  store i64 1, ptr %5, align 8
  %6 = getelementptr inbounds %struct.HiResult, ptr %2, i64 0, i32 2
  store i64 %0, ptr %6, align 8
  br label %7

7:                                                ; preds = %4, %1
  %8 = ptrtoint ptr %2 to i64
  ret i64 %8
}

define dso_local noundef i64 @hi_res_ok_bool(i64 noundef %0) local_unnamed_addr #1011 {
  %2 = tail call noalias dereferenceable_or_null(56) ptr @calloc(i64 noundef 1, i64 noundef 56) #1024
  %3 = icmp eq ptr %2, null
  br i1 %3, label %8, label %4

4:                                                ; preds = %1
  %5 = icmp ne i64 %0, 0
  %6 = zext i1 %5 to i64
  store i64 1, ptr %2, align 8
  %7 = getelementptr inbounds %struct.HiResult, ptr %2, i64 0, i32 2
  store i64 %6, ptr %7, align 8
  br label %8

8:                                                ; preds = %1, %4
  %9 = ptrtoint ptr %2 to i64
  ret i64 %9
}

define dso_local noundef i64 @hi_res_ok_str(ptr noundef readonly %0) local_unnamed_addr #1019 {
  %2 = tail call noalias dereferenceable_or_null(56) ptr @calloc(i64 noundef 1, i64 noundef 56) #1024
  %3 = icmp eq ptr %2, null
  br i1 %3, label %16, label %4

4:                                                ; preds = %1
  store i64 1, ptr %2, align 8
  %5 = getelementptr inbounds %struct.HiResult, ptr %2, i64 0, i32 1
  store i64 2, ptr %5, align 8
  %6 = icmp eq ptr %0, null
  br i1 %6, label %13, label %7

7:                                                ; preds = %4
  %8 = tail call i64 @strlen(ptr noundef nonnull dereferenceable(1) %0) #1025
  %9 = add i64 %8, 1
  %10 = tail call noalias ptr @malloc(i64 noundef %9) #1023
  %11 = icmp eq ptr %10, null
  br i1 %11, label %13, label %12

12:                                               ; preds = %7
  tail call void @llvm.memcpy.p0.p0.i64(ptr nonnull align 1 %10, ptr nonnull align 1 %0, i64 %9, i1 false)
  br label %13

13:                                               ; preds = %4, %7, %12
  %14 = phi ptr [ null, %4 ], [ %10, %12 ], [ null, %7 ]
  %15 = getelementptr inbounds %struct.HiResult, ptr %2, i64 0, i32 3
  store ptr %14, ptr %15, align 8
  br label %16

16:                                               ; preds = %13, %1
  %17 = ptrtoint ptr %2 to i64
  ret i64 %17
}

define dso_local noundef i64 @hi_res_err_int(i64 noundef %0) local_unnamed_addr #1011 {
  %2 = tail call noalias dereferenceable_or_null(56) ptr @calloc(i64 noundef 1, i64 noundef 56) #1024
  %3 = icmp eq ptr %2, null
  br i1 %3, label %6, label %4

4:                                                ; preds = %1
  %5 = getelementptr inbounds %struct.HiResult, ptr %2, i64 0, i32 5
  store i64 %0, ptr %5, align 8
  br label %6

6:                                                ; preds = %4, %1
  %7 = ptrtoint ptr %2 to i64
  ret i64 %7
}

define dso_local noundef i64 @hi_res_err_bool(i64 noundef %0) local_unnamed_addr #1011 {
  %2 = tail call noalias dereferenceable_or_null(56) ptr @calloc(i64 noundef 1, i64 noundef 56) #1024
  %3 = icmp eq ptr %2, null
  br i1 %3, label %8, label %4

4:                                                ; preds = %1
  %5 = icmp ne i64 %0, 0
  %6 = zext i1 %5 to i64
  %7 = getelementptr inbounds %struct.HiResult, ptr %2, i64 0, i32 5
  store i64 %6, ptr %7, align 8
  br label %8

8:                                                ; preds = %1, %4
  %9 = ptrtoint ptr %2 to i64
  ret i64 %9
}

define dso_local noundef i64 @hi_res_err_str(ptr noundef readonly %0) local_unnamed_addr #1019 {
  %2 = tail call noalias dereferenceable_or_null(56) ptr @calloc(i64 noundef 1, i64 noundef 56) #1024
  %3 = icmp eq ptr %2, null
  br i1 %3, label %16, label %4

4:                                                ; preds = %1
  %5 = getelementptr inbounds %struct.HiResult, ptr %2, i64 0, i32 4
  store i64 1, ptr %5, align 8
  %6 = icmp eq ptr %0, null
  br i1 %6, label %13, label %7

7:                                                ; preds = %4
  %8 = tail call i64 @strlen(ptr noundef nonnull dereferenceable(1) %0) #1025
  %9 = add i64 %8, 1
  %10 = tail call noalias ptr @malloc(i64 noundef %9) #1023
  %11 = icmp eq ptr %10, null
  br i1 %11, label %13, label %12

12:                                               ; preds = %7
  tail call void @llvm.memcpy.p0.p0.i64(ptr nonnull align 1 %10, ptr nonnull align 1 %0, i64 %9, i1 false)
  br label %13

13:                                               ; preds = %4, %7, %12
  %14 = phi ptr [ null, %4 ], [ %10, %12 ], [ null, %7 ]
  %15 = getelementptr inbounds %struct.HiResult, ptr %2, i64 0, i32 6
  store ptr %14, ptr %15, align 8
  br label %16

16:                                               ; preds = %13, %1
  %17 = ptrtoint ptr %2 to i64
  ret i64 %17
}

define dso_local i64 @hi_res_is_ok(i64 noundef %0) local_unnamed_addr #1016 {
  %2 = icmp eq i64 %0, 0
  br i1 %2, label %8, label %3

3:                                                ; preds = %1
  %4 = inttoptr i64 %0 to ptr
  %5 = load i64, ptr %4, align 8
  %6 = icmp ne i64 %5, 0
  %7 = zext i1 %6 to i64
  br label %8

8:                                                ; preds = %3, %1
  %9 = phi i64 [ 0, %1 ], [ %7, %3 ]
  ret i64 %9
}

define dso_local i64 @hi_res_is_err(i64 noundef %0) local_unnamed_addr #1016 {
  %2 = icmp eq i64 %0, 0
  br i1 %2, label %8, label %3

3:                                                ; preds = %1
  %4 = inttoptr i64 %0 to ptr
  %5 = load i64, ptr %4, align 8
  %6 = icmp eq i64 %5, 0
  %7 = zext i1 %6 to i64
  br label %8

8:                                                ; preds = %3, %1
  %9 = phi i64 [ 1, %1 ], [ %7, %3 ]
  ret i64 %9
}

define dso_local i64 @hi_res_val_int(i64 noundef %0) local_unnamed_addr #1016 {
  %2 = inttoptr i64 %0 to ptr
  %3 = icmp eq i64 %0, 0
  br i1 %3, label %14, label %4

4:                                                ; preds = %1
  %5 = load i64, ptr %2, align 8
  %6 = icmp eq i64 %5, 0
  br i1 %6, label %14, label %7

7:                                                ; preds = %4
  %8 = getelementptr inbounds %struct.HiResult, ptr %2, i64 0, i32 1
  %9 = load i64, ptr %8, align 8
  %10 = icmp eq i64 %9, 0
  br i1 %10, label %11, label %14

11:                                               ; preds = %7
  %12 = getelementptr inbounds %struct.HiResult, ptr %2, i64 0, i32 2
  %13 = load i64, ptr %12, align 8
  br label %14

14:                                               ; preds = %1, %4, %7, %11
  %15 = phi i64 [ %13, %11 ], [ 0, %7 ], [ 0, %4 ], [ 0, %1 ]
  ret i64 %15
}

define dso_local i64 @hi_res_val_fb(i64 noundef %0) local_unnamed_addr #1016 {
  %2 = inttoptr i64 %0 to ptr
  %3 = icmp eq i64 %0, 0
  br i1 %3, label %14, label %4

4:                                                ; preds = %1
  %5 = load i64, ptr %2, align 8
  %6 = icmp eq i64 %5, 0
  br i1 %6, label %14, label %7

7:                                                ; preds = %4
  %8 = getelementptr inbounds %struct.HiResult, ptr %2, i64 0, i32 1
  %9 = load i64, ptr %8, align 8
  %10 = icmp eq i64 %9, 1
  br i1 %10, label %11, label %14

11:                                               ; preds = %7
  %12 = getelementptr inbounds %struct.HiResult, ptr %2, i64 0, i32 2
  %13 = load i64, ptr %12, align 8
  br label %14

14:                                               ; preds = %1, %4, %7, %11
  %15 = phi i64 [ %13, %11 ], [ 0, %7 ], [ 0, %4 ], [ 0, %1 ]
  ret i64 %15
}

define dso_local i64 @hi_res_val_bool(i64 noundef %0) local_unnamed_addr #1016 {
  %2 = inttoptr i64 %0 to ptr
  %3 = icmp eq i64 %0, 0
  br i1 %3, label %16, label %4

4:                                                ; preds = %1
  %5 = load i64, ptr %2, align 8
  %6 = icmp eq i64 %5, 0
  br i1 %6, label %16, label %7

7:                                                ; preds = %4
  %8 = getelementptr inbounds %struct.HiResult, ptr %2, i64 0, i32 1
  %9 = load i64, ptr %8, align 8
  %10 = icmp eq i64 %9, 0
  br i1 %10, label %11, label %16

11:                                               ; preds = %7
  %12 = getelementptr inbounds %struct.HiResult, ptr %2, i64 0, i32 2
  %13 = load i64, ptr %12, align 8
  %14 = icmp ne i64 %13, 0
  %15 = zext i1 %14 to i64
  br label %16

16:                                               ; preds = %1, %4, %7, %11
  %17 = phi i64 [ %15, %11 ], [ 0, %7 ], [ 0, %4 ], [ 0, %1 ]
  ret i64 %17
}

define dso_local nonnull ptr @hi_res_val_str(i64 noundef %0) local_unnamed_addr #1016 {
  %2 = inttoptr i64 %0 to ptr
  %3 = icmp eq i64 %0, 0
  br i1 %3, label %15, label %4

4:                                                ; preds = %1
  %5 = load i64, ptr %2, align 8
  %6 = icmp eq i64 %5, 0
  br i1 %6, label %15, label %7

7:                                                ; preds = %4
  %8 = getelementptr inbounds %struct.HiResult, ptr %2, i64 0, i32 1
  %9 = load i64, ptr %8, align 8
  %10 = icmp eq i64 %9, 2
  br i1 %10, label %11, label %15

11:                                               ; preds = %7
  %12 = getelementptr inbounds %struct.HiResult, ptr %2, i64 0, i32 3
  %13 = load ptr, ptr %12, align 8
  %14 = icmp eq ptr %13, null
  br i1 %14, label %15, label %16

15:                                               ; preds = %11, %7, %4, %1
  br label %16

16:                                               ; preds = %11, %15
  %17 = phi ptr [ @.str, %15 ], [ %13, %11 ]
  ret ptr %17
}

define dso_local i64 @hi_res_get_err_int(i64 noundef %0) local_unnamed_addr #1016 {
  %2 = inttoptr i64 %0 to ptr
  %3 = icmp eq i64 %0, 0
  br i1 %3, label %14, label %4

4:                                                ; preds = %1
  %5 = load i64, ptr %2, align 8
  %6 = icmp eq i64 %5, 0
  br i1 %6, label %7, label %14

7:                                                ; preds = %4
  %8 = getelementptr inbounds %struct.HiResult, ptr %2, i64 0, i32 4
  %9 = load i64, ptr %8, align 8
  %10 = icmp eq i64 %9, 0
  br i1 %10, label %11, label %14

11:                                               ; preds = %7
  %12 = getelementptr inbounds %struct.HiResult, ptr %2, i64 0, i32 5
  %13 = load i64, ptr %12, align 8
  br label %14

14:                                               ; preds = %1, %4, %7, %11
  %15 = phi i64 [ %13, %11 ], [ 0, %7 ], [ 0, %4 ], [ 0, %1 ]
  ret i64 %15
}

define dso_local nonnull ptr @hi_res_get_err_str(i64 noundef %0) local_unnamed_addr #1016 {
  %2 = inttoptr i64 %0 to ptr
  %3 = icmp eq i64 %0, 0
  br i1 %3, label %15, label %4

4:                                                ; preds = %1
  %5 = load i64, ptr %2, align 8
  %6 = icmp eq i64 %5, 0
  br i1 %6, label %7, label %15

7:                                                ; preds = %4
  %8 = getelementptr inbounds %struct.HiResult, ptr %2, i64 0, i32 4
  %9 = load i64, ptr %8, align 8
  %10 = icmp eq i64 %9, 1
  br i1 %10, label %11, label %15

11:                                               ; preds = %7
  %12 = getelementptr inbounds %struct.HiResult, ptr %2, i64 0, i32 6
  %13 = load ptr, ptr %12, align 8
  %14 = icmp eq ptr %13, null
  br i1 %14, label %15, label %16

15:                                               ; preds = %11, %7, %4, %1
  br label %16

16:                                               ; preds = %11, %15
  %17 = phi ptr [ @.str, %15 ], [ %13, %11 ]
  ret ptr %17
}

define dso_local noundef i64 @hi_res_free(i64 noundef %0) local_unnamed_addr #1013 {
  %2 = inttoptr i64 %0 to ptr
  %3 = icmp eq i64 %0, 0
  br i1 %3, label %15, label %4

4:                                                ; preds = %1
  %5 = getelementptr inbounds %struct.HiResult, ptr %2, i64 0, i32 3
  %6 = load ptr, ptr %5, align 8
  %7 = icmp eq ptr %6, null
  br i1 %7, label %9, label %8

8:                                                ; preds = %4
  tail call void @free(ptr noundef nonnull %6) #1026
  br label %9

9:                                                ; preds = %8, %4
  %10 = getelementptr inbounds %struct.HiResult, ptr %2, i64 0, i32 6
  %11 = load ptr, ptr %10, align 8
  %12 = icmp eq ptr %11, null
  br i1 %12, label %14, label %13

13:                                               ; preds = %9
  tail call void @free(ptr noundef nonnull %11) #1026
  br label %14

14:                                               ; preds = %13, %9
  tail call void @free(ptr noundef nonnull %2) #1026
  br label %15

15:                                               ; preds = %1, %14
  ret i64 0
}





attributes #1000 = { nofree nounwind memory(write, argmem: none, inaccessiblemem: readwrite) "min-legal-vector-width"="0" "no-trapping-math"="true" "stack-protector-buffer-size"="8" "target-cpu"="x86-64" "target-features"="+cmov,+cx8,+fxsr,+mmx,+sse,+sse2,+x87" "tune-cpu"="generic" }
attributes #1001 = { mustprogress nocallback nofree nosync nounwind willreturn memory(argmem: readwrite) }
attributes #1002 = { mustprogress nofree nounwind willreturn allockind("alloc,uninitialized") allocsize(0) memory(inaccessiblemem: readwrite) "alloc-family"="malloc" "no-trapping-math"="true" "stack-protector-buffer-size"="8" "target-cpu"="x86-64" "target-features"="+cmov,+cx8,+fxsr,+mmx,+sse,+sse2,+x87" "tune-cpu"="generic" }
attributes #1003 = { mustprogress nofree nounwind willreturn allockind("alloc,zeroed") allocsize(0,1) memory(inaccessiblemem: readwrite) "alloc-family"="malloc" "no-trapping-math"="true" "stack-protector-buffer-size"="8" "target-cpu"="x86-64" "target-features"="+cmov,+cx8,+fxsr,+mmx,+sse,+sse2,+x87" "tune-cpu"="generic" }
attributes #1004 = { mustprogress nofree norecurse nosync nounwind willreturn memory(argmem: read) "min-legal-vector-width"="0" "no-trapping-math"="true" "stack-protector-buffer-size"="8" "target-cpu"="x86-64" "target-features"="+cmov,+cx8,+fxsr,+mmx,+sse,+sse2,+x87" "tune-cpu"="generic" }
attributes #1005 = { nofree nounwind memory(read, inaccessiblemem: none) "min-legal-vector-width"="0" "no-trapping-math"="true" "stack-protector-buffer-size"="8" "target-cpu"="x86-64" "target-features"="+cmov,+cx8,+fxsr,+mmx,+sse,+sse2,+x87" "tune-cpu"="generic" }
attributes #1006 = { nounwind "min-legal-vector-width"="0" "no-trapping-math"="true" "stack-protector-buffer-size"="8" "target-cpu"="x86-64" "target-features"="+cmov,+cx8,+fxsr,+mmx,+sse,+sse2,+x87" "tune-cpu"="generic" }
attributes #1007 = { mustprogress nounwind willreturn allockind("free") memory(argmem: readwrite, inaccessiblemem: readwrite) "alloc-family"="malloc" "no-trapping-math"="true" "stack-protector-buffer-size"="8" "target-cpu"="x86-64" "target-features"="+cmov,+cx8,+fxsr,+mmx,+sse,+sse2,+x87" "tune-cpu"="generic" }
attributes #1008 = { nofree nounwind "min-legal-vector-width"="0" "no-trapping-math"="true" "stack-protector-buffer-size"="8" "target-cpu"="x86-64" "target-features"="+cmov,+cx8,+fxsr,+mmx,+sse,+sse2,+x87" "tune-cpu"="generic" }
attributes #1009 = { mustprogress nofree nounwind willreturn memory(argmem: read) "no-trapping-math"="true" "stack-protector-buffer-size"="8" "target-cpu"="x86-64" "target-features"="+cmov,+cx8,+fxsr,+mmx,+sse,+sse2,+x87" "tune-cpu"="generic" }
attributes #1010 = { mustprogress nocallback nofree nounwind willreturn memory(argmem: readwrite) }
attributes #1011 = { mustprogress nofree nounwind willreturn memory(write, argmem: none, inaccessiblemem: readwrite) "min-legal-vector-width"="0" "no-trapping-math"="true" "stack-protector-buffer-size"="8" "target-cpu"="x86-64" "target-features"="+cmov,+cx8,+fxsr,+mmx,+sse,+sse2,+x87" "tune-cpu"="generic" }
attributes #1012 = { mustprogress nofree norecurse nosync nounwind willreturn memory(write, argmem: readwrite, inaccessiblemem: none) "min-legal-vector-width"="0" "no-trapping-math"="true" "stack-protector-buffer-size"="8" "target-cpu"="x86-64" "target-features"="+cmov,+cx8,+fxsr,+mmx,+sse,+sse2,+x87" "tune-cpu"="generic" }
attributes #1013 = { mustprogress nounwind willreturn "min-legal-vector-width"="0" "no-trapping-math"="true" "stack-protector-buffer-size"="8" "target-cpu"="x86-64" "target-features"="+cmov,+cx8,+fxsr,+mmx,+sse,+sse2,+x87" "tune-cpu"="generic" }
attributes #1014 = { mustprogress nofree nounwind willreturn memory(inaccessiblemem: readwrite) "min-legal-vector-width"="0" "no-trapping-math"="true" "stack-protector-buffer-size"="8" "target-cpu"="x86-64" "target-features"="+cmov,+cx8,+fxsr,+mmx,+sse,+sse2,+x87" "tune-cpu"="generic" }
attributes #1015 = { mustprogress nofree norecurse nosync nounwind willreturn memory(argmem: write) "min-legal-vector-width"="0" "no-trapping-math"="true" "stack-protector-buffer-size"="8" "target-cpu"="x86-64" "target-features"="+cmov,+cx8,+fxsr,+mmx,+sse,+sse2,+x87" "tune-cpu"="generic" }
attributes #1016 = { mustprogress nofree norecurse nosync nounwind willreturn memory(read, inaccessiblemem: none) "min-legal-vector-width"="0" "no-trapping-math"="true" "stack-protector-buffer-size"="8" "target-cpu"="x86-64" "target-features"="+cmov,+cx8,+fxsr,+mmx,+sse,+sse2,+x87" "tune-cpu"="generic" }
attributes #1017 = { mustprogress nofree norecurse nosync nounwind willreturn memory(write, inaccessiblemem: none) "min-legal-vector-width"="0" "no-trapping-math"="true" "stack-protector-buffer-size"="8" "target-cpu"="x86-64" "target-features"="+cmov,+cx8,+fxsr,+mmx,+sse,+sse2,+x87" "tune-cpu"="generic" }
attributes #1018 = { mustprogress nofree norecurse nosync nounwind willreturn memory(none) "min-legal-vector-width"="0" "no-trapping-math"="true" "stack-protector-buffer-size"="8" "target-cpu"="x86-64" "target-features"="+cmov,+cx8,+fxsr,+mmx,+sse,+sse2,+x87" "tune-cpu"="generic" }
attributes #1019 = { mustprogress nofree nounwind willreturn "min-legal-vector-width"="0" "no-trapping-math"="true" "stack-protector-buffer-size"="8" "target-cpu"="x86-64" "target-features"="+cmov,+cx8,+fxsr,+mmx,+sse,+sse2,+x87" "tune-cpu"="generic" }
attributes #1020 = { mustprogress nounwind willreturn allockind("realloc") allocsize(1) memory(argmem: readwrite, inaccessiblemem: readwrite) "alloc-family"="malloc" "no-trapping-math"="true" "stack-protector-buffer-size"="8" "target-cpu"="x86-64" "target-features"="+cmov,+cx8,+fxsr,+mmx,+sse,+sse2,+x87" "tune-cpu"="generic" }
attributes #1021 = { nocallback nofree nosync nounwind speculatable willreturn memory(none) }
attributes #1022 = { nocallback nofree nounwind willreturn memory(argmem: write) }
attributes #1023 = { nounwind allocsize(0) }
attributes #1024 = { nounwind allocsize(0,1) }
attributes #1025 = { nounwind willreturn memory(read) }
attributes #1026 = { nounwind }
attributes #1027 = { nounwind allocsize(1) }
