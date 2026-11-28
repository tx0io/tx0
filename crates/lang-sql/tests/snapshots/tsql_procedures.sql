SET NOCOUNT ON;
GO
CREATE PROCEDURE [dbo].[usp_Transfer]
    @From INT,
    @To INT,
    @Amount MONEY = 0,
    @NewBalance MONEY OUTPUT
WITH EXECUTE AS OWNER
AS
BEGIN
    SET NOCOUNT ON;
    DECLARE @Balance MONEY, @Sql NVARCHAR(MAX);
    DECLARE @Rows TABLE (Id INT PRIMARY KEY, Name NVARCHAR(50));
    BEGIN TRY
        BEGIN TRANSACTION;
        SELECT @Balance = Balance FROM dbo.Accounts WITH (NOLOCK) WHERE Id = @From;
        IF @Balance < @Amount
            THROW 50001, N'Insufficient funds', 1;
        ELSE
            UPDATE dbo.Accounts SET Balance -= @Amount WHERE Id = @From;
        UPDATE TOP (1) a SET a.Balance = a.Balance + @Amount
        FROM dbo.Accounts AS a INNER JOIN #Pending p ON p.Id = a.Id
        WHERE a.Id = @To;
        SET @Sql = N'SELECT * FROM ' + QUOTENAME(@Table);
        EXEC sp_executesql @Sql, N'@p INT', @p = @To;
        EXEC dbo.Audit @From, @To, @Amount OUTPUT;
        COMMIT TRANSACTION;
    END TRY
    BEGIN CATCH
        IF @@TRANCOUNT > 0 ROLLBACK TRANSACTION;
        PRINT ERROR_MESSAGE();
        RETURN -1;
    END CATCH
    WHILE @Balance > 0
    BEGIN
        SET @Balance = @Balance - 1
        IF @Balance = 5 BREAK
    END
    SELECT TOP 10 PERCENT Name = p.Name, p.[Order Date] FROM dbo.People p ORDER BY p.Name
    RETURN 0
END
GO
