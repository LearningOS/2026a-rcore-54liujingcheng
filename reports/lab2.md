在PCBInner中新增available, allocation, need三个数据结构，并增加辅助哈希表s_a, m_a用来从mutex和semaphore的编号转入available使用的编号，并记录当前死锁检查是否开启的标志

构造新进程和fork子进程的部分都需要增加字段

构造新线程的时候，即thread_create，会使n变大，需要往allocation和need中新增全零向量

创建新mutex锁时，会使m增大，allocation与need新增一列0。available增加一个元素：1。m_a在新mutex_id和available最后元素之间建立映射。semaphore情况类似，只是增加的元素是信号量。

由于不想改动代码，所以调整了几个接口，给lock/unlock传入了syscall中的id参数，这样使得接口解耦不太好，但是至少能跑。

旋转锁：在syscall中提前给对应的need+1,表示当前有一个请求，这样算法预演的是syscall产生效果后的局面而不是旧的局面。然后核心算法判断。主要看mutex.rs的部分：
1. 请求锁同时没有占用，need被直接满足-1，对应allocation+1,available-1
2. 请求锁同时被占用，此时没有发生实际分配，也没有need满足，线程被轮转走了，不用动任何东西
3. 释放锁，不需要动need因为need在syscall的时候提出，在轮转到空锁时被满足，unlock锁的时候一定是满足need的情形。allocation-1,available+1。

阻塞锁：在syscall中提前给对应的need+1,表示当前有一个请求。然后核心算法判断。主要看mutex.rs的部分：
1. 请求锁同时没有被占用，同旋转锁处理
2. 解锁并有线程等待，对自己的allocation-1.由于只是移交锁的逻辑主人，依然被占用，所以不修改available。而且需要修改下一个选择的线程的allocation+1和need-1,然后wakeup。值得一提的是不能“在lock阻塞代码后面写修改need和allocation”，比如A持有锁然后B申请并堵塞，A释放锁，唤醒B但是没有B记账，接下来A又调用lock，在算法判断阶段发现“没有人持有锁却有人请求锁”，导致明明可以持有锁却报错死锁。
3. 解锁并无等待alloc-1,availd+1
4. 请求锁并有占用，阻塞，由2,什么也不用处理

semaphore：同阻塞锁，但是注意只有在alloc>0的时候才能让alloc-1,测试样例里面有先调用up的。

condvar：在syscall的入口对need+1,这里的入口也需要给need+1。

核心算法：就是预演一遍能不能把所有的进程释放完。注意满足条件的进程是对每一种资源，也就是每一个j都成立那个不等式，然后也是所有work[j]累加。不是随便选一个j。